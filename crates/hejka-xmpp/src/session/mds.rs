//! Przeczytane na innym urządzeniu (XEP-0490): prywatny węzeł PEP z ostatnią przeczytaną wiadomością
//! każdej rozmowy i pokoju. Działa razem ze znacznikami „przeczytane” ([`crate::Extras::markers`]).
//!
//! Sesja pamięta ostatnią wiadomość przychodzącą rozmowy (`stanza-id`). Przeczytanie jej tutaj idzie na
//! serwer, a gdy pozycja z serwera wskazuje właśnie ją – rozmowę przeczytano gdzie indziej.
//! Pozycje przyjmujemy tylko od własnego konta.

use std::collections::HashMap;

use tokio_xmpp::jid::{BareJid, Jid};
use tokio_xmpp::minidom::Element;
use tokio_xmpp::minidom::rxml::xml_ncname;
use tokio_xmpp::parsers::iq::Iq;
use tokio_xmpp::parsers::message::Message;
use tokio_xmpp::parsers::pubsub::event::{Event as PubSubEvent, Payload};
use tokio_xmpp::parsers::pubsub::pubsub::{Item, Items, Publish};
use tokio_xmpp::parsers::pubsub::{ItemId, NodeName, PubSub};

use super::mam::{NS_SID, valid_stable_id};
use super::{Pending, Session};
use crate::Event;

pub(super) const NODE: &str = "urn:xmpp:mds:displayed:0";
/// Najwięcej pamiętanych rozmów.
const MAX_CHATS: usize = 2000;

/// Ostatnie wiadomości rozmów: adres → `stanza-id`.
#[derive(Default)]
pub(super) struct Read {
    /// Ostatnia przychodząca (także z archiwum serwera).
    last: HashMap<String, String>,
    /// Ostatnia przeczytana według serwera.
    displayed: HashMap<String, String>,
}

fn put(map: &mut HashMap<String, String>, peer: &str, sid: &str) {
    if map.contains_key(peer) || map.len() < MAX_CHATS {
        map.insert(peer.to_owned(), sid.to_owned());
    }
}

/// Pozycja węzła: rozmowa i ostatnia przeczytana w niej wiadomość.
fn entry(id: Option<&ItemId>, payload: Option<&Element>) -> Option<(String, String)> {
    let peer = id?.0.parse::<Jid>().ok()?.to_string();
    let sid = payload
        .filter(|p| p.is("displayed", NODE))?
        .get_child("stanza-id", NS_SID)?
        .attr("id")
        .filter(|i| valid_stable_id(i))?;
    Some((peer, sid.to_owned()))
}

impl Session {
    /// Po zalogowaniu: co przeczytano na innych urządzeniach (przed pobraniem archiwum serwera).
    pub(super) async fn mds_fetch(&mut self) {
        if !self.extras.markers {
            return;
        }
        let id = self.track(Pending::Displayed, None);
        let q = PubSub::Items(Items::new(NODE));
        self.send(Iq::from_get(id, q)).await;
    }

    pub(super) fn mds_result(&mut self, payload: Option<Element>) {
        let Some(Ok(PubSub::Items(items))) = payload.map(PubSub::try_from) else {
            return;
        };
        for i in items.items.iter().take(MAX_CHATS) {
            self.mds_seen(entry(i.id.as_ref(), i.payload.as_ref()));
        }
    }

    /// Powiadomienie PEP; `true` – obsłużone.
    pub(super) fn mds_message_in(&mut self, m: &Message) -> bool {
        let Some(event) = m
            .payloads
            .iter()
            .find(|p| p.is("event", super::files::NS_PUBSUB_EVENT))
            .and_then(|p| PubSubEvent::try_from(p.clone()).ok())
        else {
            return false;
        };
        let Payload::Items {
            node, published, ..
        } = event.payload
        else {
            return false;
        };
        if node.0 != NODE {
            return false;
        }
        let mine = m
            .from
            .as_ref()
            .is_none_or(|f| f.resource().is_none() && f.to_bare() == self.me);
        if mine && self.extras.markers {
            for i in published.iter().take(MAX_CHATS) {
                self.mds_seen(entry(i.id.as_ref(), i.payload.as_ref()));
            }
        }
        true
    }

    fn mds_seen(&mut self, entry: Option<(String, String)>) {
        let Some((peer, sid)) = entry else {
            return;
        };
        let all = self.read.last.get(&peer) == Some(&sid);
        let known = self.read.displayed.get(&peer) == Some(&sid);
        put(&mut self.read.displayed, &peer, &sid);
        // Własna publikacja też wraca powiadomieniem – wtedy pozycja jest już znana.
        if all && !known {
            self.emit(Event::ReadElsewhere { peer });
        }
    }

    /// Nowa wiadomość przychodząca `sid` w rozmowie; `true` – serwer mówi, że już przeczytana.
    pub(super) fn mds_note(&mut self, peer: &str, sid: &str) -> bool {
        if sid.is_empty() {
            return false;
        }
        put(&mut self.read.last, peer, sid);
        self.extras.markers && self.read.displayed.get(peer).is_some_and(|d| d == sid)
    }

    /// Rozmowa przeczytana w programie – na serwer, jeśli doszło coś nowego.
    pub(super) async fn mds_publish(&mut self, jid: &str) {
        if !self.extras.markers || !self.online {
            return;
        }
        let Ok(peer) = jid.trim().parse::<Jid>() else {
            return;
        };
        let key = peer.to_string();
        let Some(sid) = self.read.last.get(&key).cloned() else {
            return;
        };
        if self.read.displayed.get(&key) == Some(&sid) {
            return;
        }
        put(&mut self.read.displayed, &key, &sid);
        // Identyfikator nadał pokój albo serwer własnego konta.
        let bare: BareJid = peer.to_bare();
        let by = if peer.resource().is_none() && self.rooms.contains_key(&bare) {
            bare
        } else {
            self.me.clone()
        };
        let stanza_id = Element::builder("stanza-id", NS_SID)
            .attr(xml_ncname!("id").into(), sid)
            .attr(xml_ncname!("by").into(), by.to_string())
            .build();
        let id = self.track(Pending::BookmarkSet, None);
        let q = PubSub::Publish {
            publish: Publish {
                node: NodeName(NODE.into()),
                items: vec![Item {
                    id: Some(ItemId(key)),
                    publisher: None,
                    payload: Some(
                        Element::builder("displayed", NODE)
                            .append(stanza_id)
                            .build(),
                    ),
                }],
            },
            // Jak zakładki: prywatny, trwały, bez limitu pozycji (XEP-0490 §3).
            publish_options: Some(super::bookmarks::publish_options()),
        };
        self.send(Iq::from_set(id, q)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_are_validated() {
        let el = |xml: &str| xml.parse::<Element>().unwrap();
        let ok = el("<displayed xmlns='urn:xmpp:mds:displayed:0'>\
             <stanza-id xmlns='urn:xmpp:sid:0' by='jan@x' id='s1'/></displayed>");
        let id = |s: &str| ItemId(s.into());
        assert_eq!(
            entry(Some(&id("ola@x")), Some(&ok)),
            Some(("ola@x".into(), "s1".into()))
        );
        assert_eq!(entry(Some(&id("@@")), Some(&ok)), None);
        assert_eq!(entry(None, Some(&ok)), None);
        let bad = el("<displayed xmlns='urn:xmpp:mds:displayed:0'/>");
        assert_eq!(entry(Some(&id("ola@x")), Some(&bad)), None);
    }
}
