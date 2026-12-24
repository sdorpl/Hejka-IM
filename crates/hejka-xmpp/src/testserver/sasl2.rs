//! Szybkie logowanie serwera testowego: SASL2 (XEP-0388), Bind 2 (XEP-0386), wznowienie sesji
//! w logowaniu (XEP-0198 §9) i tokeny (XEP-0484, HT-SHA-256-NONE – serwer jest bez TLS).

use super::*;
use ring::hmac;
use tokio_xmpp::parsers::{bind2, sasl2};

const HT: &str = "HT-SHA-256-NONE";
/// Ważność wydawanych tokenów (sekundy).
const TOKEN_LIFE: i64 = 14 * 24 * 3600;

/// Wydany token: użytkownik i identyfikator programu.
pub(super) type Tokens = HashMap<String, (String, uuid::Uuid)>;

/// Co ogłasza serwer.
pub(super) fn offer(plain_only: bool, basic: bool) -> sasl2::Authentication {
    let mut mechanisms = vec!["PLAIN".to_owned()];
    if !plain_only {
        mechanisms.push("SCRAM-SHA-256".to_owned());
    }
    sasl2::Authentication {
        mechanisms,
        inline: Some(sasl2::InlineFeatures {
            bind2: Some(bind2::BindFeature {
                inline_features: (!basic).then(|| ns::SM.to_owned()).into_iter().collect(),
            }),
            sm: (!basic).then_some(sm::StreamManagement { optional: false }),
            payloads: vec![
                format!(
                    "<fast xmlns='{}'><mechanism>{HT}</mechanism></fast>",
                    ns::FAST
                )
                .parse()
                .expect("stały XML"),
            ],
        }),
    }
}

/// Zalogowany klient: użytkownik, sesja (gdy ustalona w logowaniu) i czy ją wznowiono.
pub(super) struct Done {
    pub local: String,
    pub session: Option<Session>,
    pub resumed: bool,
}

/// `<authenticate/>` klienta. `None` – odmowa (klient może próbować dalej w tym samym strumieniu).
pub(super) async fn authenticate(
    s: &mut Stream,
    shared: &Arc<Mutex<Shared>>,
    el: Element,
) -> io::Result<Option<Done>> {
    let Ok(auth) = sasl2::Authenticate::try_from(el) else {
        return Ok(None);
    };
    let initial = auth.initial_response.clone().unwrap_or_default();
    let checked = match auth.mechanism.as_str() {
        HT => check_token(&lock(shared).tokens, &initial, auth.user_agent.id),
        "PLAIN" => check_plain(shared, &initial).map(|l| (l, None)),
        name => {
            let users = scram::Users(lock(shared).users.clone());
            match scram::mechanism(name, users) {
                Some(mut m) => scram_exchange(s, m.as_mut(), &initial).await?,
                None => None,
            }
        }
    };
    let Some((local, additional_data)) = checked else {
        let failure = Element::builder("failure", ns::SASL2)
            .append(Element::builder("not-authorized", ns::SASL).build())
            .build();
        s.send(&failure).await?;
        return Ok(None);
    };
    let domain = {
        let mut st = lock(shared);
        st.logins
            .push((local.clone(), format!("2:{}", auth.mechanism)));
        st.domain.clone()
    };
    let find = |name: &str, ns: &str| auth.payloads.iter().find(|e| e.is(name, ns)).cloned();
    let mut payloads = Vec::new();
    if find("request-token", ns::FAST).is_some() {
        let mut st = lock(shared);
        st.next_token += 1;
        let token = format!("token-{}", st.next_token);
        st.tokens
            .insert(token.clone(), (local.clone(), auth.user_agent.id));
        let expiry = chrono::Utc::now() + chrono::Duration::seconds(TOKEN_LIFE);
        payloads.push(
            format!(
                "<token xmlns='{}' token='{token}' expiry='{}'/>",
                ns::FAST,
                expiry.to_rfc3339()
            )
            .parse()
            .expect("stały XML"),
        );
    }
    let mut resumed = false;
    let mut session = None;
    if let Some(Ok(r)) = find("resume", ns::SM).map(sm::Resume::try_from) {
        match resume(shared, &r) {
            Some((back, answer)) => {
                payloads.push(answer.into());
                resumed = true;
                session = Some(back);
            }
            // Jak prawdziwe serwery: bez atrybutu `h`.
            None => payloads.push(Element::builder("failed", ns::SM).build()),
        }
    }
    if let Some(Ok(query)) = find("bind", ns::BIND2)
        .filter(|_| !resumed)
        .map(bind2::BindQuery::try_from)
    {
        let id = auth.user_agent.id.simple().to_string();
        let resource = format!("{}/{}", query.tag.unwrap_or_default(), &id[..8]);
        let Some(full) = bind(shared, &domain, &local, Some(&resource)) else {
            return Ok(None);
        };
        let mut new = open_session(shared, full);
        let mut bound = Element::builder("bound", ns::BIND2).build();
        if query.payloads.iter().any(|e| e.is("enable", ns::SM)) {
            let (sm, enabled) = enable(shared);
            new.sm = Some(sm);
            bound.append_child(enabled.into());
        }
        payloads.push(bound);
        session = Some(new);
    }
    let id = match &session {
        Some(s) => s.me.to_string(),
        None => format!("{local}@{domain}"),
    };
    let success = sasl2::Success {
        additional_data,
        authorization_identifier: id.parse().map_err(io::Error::other)?,
        payloads,
    };
    s.send(&Element::from(success)).await?;
    Ok(Some(Done {
        local,
        session,
        resumed,
    }))
}

type Checked = Option<(String, Option<Vec<u8>>)>;

/// `nazwa \0 HMAC(token, "Initiator")`; zwraca dowód serwera.
fn check_token(tokens: &Tokens, data: &[u8], client: uuid::Uuid) -> Checked {
    let zero = data.iter().position(|b| *b == 0)?;
    let (user, hash) = (std::str::from_utf8(&data[..zero]).ok()?, &data[zero + 1..]);
    tokens
        .iter()
        .filter(|(_, (u, id))| u == user && *id == client)
        .find_map(|(token, _)| {
            let key = hmac::Key::new(hmac::HMAC_SHA256, token.as_bytes());
            hmac::verify(&key, b"Initiator", hash).ok()?;
            let proof = hmac::sign(&key, b"Responder").as_ref().to_vec();
            Some((user.to_owned(), Some(proof)))
        })
}

async fn scram_exchange(
    s: &mut Stream,
    m: &mut (dyn sasl::server::Mechanism + Send),
    initial: &[u8],
) -> io::Result<Checked> {
    let mut data = initial.to_vec();
    loop {
        match scram::step(m, &data) {
            Ok(Ok((user, proof))) => return Ok(Some((user, Some(proof)))),
            Ok(Err(sasl_data)) => {
                s.send(&Element::from(sasl2::Challenge { sasl_data }))
                    .await?;
                match next_element(s).await.map(sasl2::Response::try_from) {
                    Some(Ok(r)) => data = r.sasl_data,
                    _ => return Ok(None),
                }
            }
            Err(()) => return Ok(None),
        }
    }
}
