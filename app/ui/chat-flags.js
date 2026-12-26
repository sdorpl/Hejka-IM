// Stany rozmów wspólne z siecią dodatku (od 0.9.34; app/src/chat_state.rs): wyciszenie, ukrycie na liście rozmów
// i „Usuń u mnie”. Pozycje menu dla wszystkich okien – tylko dla sieci, która dany stan uzgadnia (`chat_state`
// w opisie dodatku). Ładowany przed skryptem okna.
"use strict";

const HejkaFlags = (() => {
  const { invoke, listen } = Hejka;
  const say = (e) => Hejka.notice(e);
  const HOUR = 3600;
  let flags = new Map(); // „konto|adres małymi literami” → { muted, archived }

  const keyOf = (r) => `${r.account}|${r.jid.toLowerCase()}`;
  const flagsOf = (r) => flags.get(keyOf(r)) || { muted: 0, archived: false };
  const netOf = (jid) => Hejka.roomProtocolOf(jid) || Hejka.protocolOf(jid);
  /** Czy sieć rozmowy uzgadnia stan `state`: „hide”, „mute”, „pin”, „archive”. */
  const shares = (r, state) => {
    const p = r.jid.includes("/") ? null : netOf(r.jid);
    return Boolean(p && (p.chat_state || []).includes(state));
  };
  const muted = (r) => {
    const until = flagsOf(r).muted;
    return until === -1 || until > Date.now() / 1000;
  };
  const archived = (r) => flagsOf(r).archived;

  let seq = 0;
  async function load() {
    const n = ++seq;
    const list = await invoke("chat_flags").catch(() => null);
    if (n !== seq || !Array.isArray(list)) return;
    flags = new Map(list.map((f) => [keyOf(f), f]));
    document.dispatchEvent(new Event("hejka-chat-flags"));
  }

  const mute = (r, until) => invoke("chat_mute", { account: r.account, jid: r.jid, until }).catch(say);
  const muteFor = (r, secs) => mute(r, Math.floor(Date.now() / 1000) + secs);
  const archive = (r, on) => invoke("chat_archive", { account: r.account, jid: r.jid, on }).catch(say);

  /** Pozycje menu rozmowy `{account, jid}`; sieć bez tych stanów – pusta lista. */
  function items(r) {
    const out = [];
    if (shares(r, "mute")) {
      out.push(muted(r) ? { label: tr("Wyłącz wyciszenie"), action: () => mute(r, 0) }
        : { label: tr("Wycisz"), sub: [
          { label: tr("Na 8 godzin"), action: () => muteFor(r, 8 * HOUR) },
          { label: tr("Na tydzień"), action: () => muteFor(r, 7 * 24 * HOUR) },
          { label: tr("Na stałe"), action: () => mute(r, -1) },
        ] });
    }
    if (shares(r, "archive")) {
      out.push(archived(r) ? { label: tr("Przywróć na listę rozmów"), action: () => archive(r, false) }
        : { label: tr("Ukryj do nowej wiadomości"), action: () => archive(r, true) });
    }
    return out;
  }

  /** „Usuń u mnie…” dla wiersza rozmowy `c` z identyfikatorem sieci; inna sieć – undefined. */
  function hideItem(c, line) {
    if (line.system || !line.has_id || !shares(c, "hide")) return undefined;
    return { label: tr("Usuń u mnie…"), danger: true, action: async () => {
      if (!await Hejka.confirm(tr("Usuń u mnie"),
        tr("Usunąć tę wiadomość z twoich urządzeń? Pozostałe osoby nadal będą ją widzieć."))) return;
      invoke("chat_hide_line", { account: c.account, jid: c.jid, line: line.id }).catch(say);
    } };
  }

  listen("chat-flags-changed", load);
  load();

  return { items, hideItem, shares, muted, archived, archive };
})();
