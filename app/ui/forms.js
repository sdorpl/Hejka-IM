// Formularze z serwera (XEP-0004 i starsze pola rejestracji/wyszukiwania) – wspólne dla
// konfiguracji pokoju, wyszukiwania i transportów. Etykiety i wartości z sieci – tylko
// textContent i value.
"use strict";

const HejkaForms = (() => {
  const { h, invoke, ask } = Hejka;
  const truthy = (v) => v === "1" || v === "true";

  function fieldNode(f) {
    const label = f.label || f.var;
    let input;
    let read;
    switch (f.kind) {
      case "fixed":
        return h("p", { class: "fixed" }, f.values.join("\n"));
      case "hidden":
        return { node: null, read: () => f.values, field: f };
      case "boolean":
        input = h("input", { type: "checkbox", checked: truthy(f.values[0]) });
        read = () => [input.checked ? "1" : "0"];
        return { node: h("label", { class: "check" }, input, " ", h("span", { class: f.required ? "required" : null }, label),
          f.desc ? h("span", { class: "desc" }, ` – ${f.desc}`) : null), read, field: f };
      case "list-single":
      case "list-multi": {
        const multi = f.kind === "list-multi";
        input = h("select", { multiple: multi, size: multi ? Math.min(6, Math.max(2, f.options.length)) : null },
          f.options.map((o) => h("option", { value: o.value, selected: f.values.includes(o.value) }, o.label || o.value)));
        read = () => [...input.selectedOptions].map((o) => o.value);
        break;
      }
      case "text-multi":
      case "jid-multi":
        input = h("textarea", { rows: 3, maxlength: 65536 });
        input.value = f.values.join("\n");
        read = () => input.value.split("\n").map((s) => s.trim()).filter(Boolean);
        break;
      default:
        input = h("input", { type: f.kind === "text-private" ? "password" : "text", maxlength: 4096, autocomplete: "off" });
        input.value = f.values[0] || "";
        read = () => (input.value ? [input.value] : []);
    }
    // Obrazek do przepisania (CAPTCHA, XEP-0158) – rodzaj i base64 sprawdzone w programie.
    const media = f.media ? h("img", { class: "captcha", alt: "Obrazek do przepisania",
      src: `data:${f.media.mime};base64,${f.media.data}` }) : null;
    return { node: h("label", { class: "field" }, h("span", { class: f.required ? "required" : null }, label), media, input,
      f.desc ? h("span", { class: "desc" }, f.desc) : null), read, field: f, input };
  }

  /**
   * Wstawia formularz do `box`; zwraca { read() → [[pole, [wartości]]], clear() }.
   * `empty` – napis, gdy formularz nie ma pól.
   */
  function render(box, form, empty) {
    const inputs = [];
    const nodes = [];
    if (form.instructions) nodes.push(h("p", { class: "instructions" }, form.instructions));
    for (const f of form.fields) {
      const r = fieldNode(f);
      if (r instanceof Node) { nodes.push(r); continue; }
      inputs.push(r);
      if (r.node) nodes.push(r.node);
    }
    if (!form.fields.length && empty) nodes.push(h("p", { class: "wait" }, empty));
    box.replaceChildren(...nodes);
    return {
      read: () => inputs.filter((i) => i.field.var).map((i) => [i.field.var, i.read()]),
      clear: () => inputs.forEach((i) => {
        if (!i.input) return;
        if (i.input.type === "checkbox") i.input.checked = false;
        else if (i.input.tagName === "SELECT") i.input.selectedIndex = -1;
        else i.input.value = "";
      }),
      first: () => (inputs.find((i) => i.input) || {}).input,
    };
  }

  /**
   * Rejestracja nowego konta Jabber (wzór: kreator kont, „Chcę założyć nowe konto Jabber”):
   * serwer → formularz serwera (z obrazkiem CAPTCHA) → konto dodane. Zwraca id konta albo null.
   */
  async function registerAccount() {
    let form = null;
    const start = await ask({ title: "Nowe konto Jabber – rejestracja",
      text: "Wybierz serwer, na którym chcesz założyć konto. Login i hasło wybierzesz w następnym kroku.",
      fields: [
        { name: "server", label: "Serwer", placeholder: "np. jabber.org", max: 253 },
        { name: "tls", label: "Szyfrowanie", type: "select", value: "start_tls",
          options: [["start_tls", "STARTTLS (zalecane)"], ["direct", "TLS od początku (port 5223)"],
            ["none", "Bez szyfrowania (tylko serwer na tym komputerze)"]] },
        { name: "host", label: "Adres serwera (gdy inny niż nazwa)", max: 253 },
        { name: "port", label: "Port (puste – domyślny)", max: 5 },
      ],
      ok: "Dalej",
      validate: async (v) => {
        const port = v.port.trim() ? Number(v.port) : null;
        if (port !== null && !(Number.isInteger(port) && port > 0 && port < 65536)) return "Port musi być liczbą od 1 do 65535";
        try {
          form = await invoke("account_register_open", { server: v.server, tls: v.tls,
            host: v.host.trim() || null, port });
          return null;
        } catch (e) {
          return e;
        }
      } });
    if (!start || !form) return null;
    try {
      return await formDialog(form, start.server.trim().toLowerCase());
    } finally {
      invoke("account_register_close").catch(() => {});
    }
  }

  /** Okno formularza rejestracji; zwraca id dodanego konta albo null. */
  function formDialog(first, server) {
    return new Promise((resolve) => {
      let form = first;
      let reader = null;
      const box = h("div", { class: "form register-form" });
      const err = h("p", { class: "error", role: "alert" });
      const web = h("p", { class: "text" });
      const connect = h("input", { type: "checkbox", checked: true });
      const fresh = h("button", { type: "button", class: "button", onclick: async () => {
        try { show(await invoke("account_register_refresh")); } catch (e) { err.textContent = String(e); }
      } }, "Nowy obrazek");
      function show(f) {
        form = f;
        reader = render(box, f.form, "Serwer nie podał pól formularza.");
        fresh.hidden = !f.captcha;
        // Rejestracja tylko na stronie WWW (wzór: „Alternatywnie ten serwer pozwala na utworzenie konta przy pomocy formularza WWW”).
        web.replaceChildren(...(f.web ? ["Alternatywnie ten serwer pozwala na utworzenie konta przy pomocy formularza WWW. ",
          h("button", { type: "button", class: "link-button", onclick: () => invoke("open_url", { url: f.web }).catch((e) => { err.textContent = String(e); }) },
            "Otwórz stronę rejestracji"), " Po utworzeniu konta możesz je dodać do programu."] : []));
        const input = reader.first();
        if (input) input.focus();
      }
      const el = h("form", { method: "dialog", novalidate: true },
        h("h1", {}, `Nowe konto na ${server}`), box, web,
        h("label", { class: "check" }, connect, " Połącz po założeniu konta"), err,
        h("div", { class: "buttons" },
          h("button", { type: "submit", class: "button" }, "Zarejestruj"), fresh,
          h("button", { type: "button", class: "button", onclick: () => finish(null) }, "Anuluj")));
      const dlg = h("dialog", { class: "ask register-dialog" }, el);
      let done = false;
      function finish(v) {
        if (done) return;
        done = true;
        dlg.close();
        dlg.remove();
        resolve(v);
      }
      el.addEventListener("submit", async (ev) => {
        ev.preventDefault();
        if (!form.form.fields.length) return;
        err.textContent = "Trwa rejestracja…";
        try {
          const r = await invoke("account_register_submit", { answer: reader.read(), connect: connect.checked });
          if (r.account !== null && r.account !== undefined) {
            Hejka.notice(`Konto ${r.jid} zostało założone i dodane do programu.`);
            return finish(r.account);
          }
          err.textContent = r.failure.reason;
          if (r.failure.form) show(r.failure.form);
        } catch (e) {
          err.textContent = String(e);
        }
      });
      dlg.addEventListener("cancel", (ev) => { ev.preventDefault(); finish(null); });
      document.body.append(dlg);
      dlg.showModal();
      show(form);
    });
  }

  return { render, registerAccount };
})();
