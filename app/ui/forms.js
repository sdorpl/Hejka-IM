// Formularze z serwera (XEP-0004 i starsze pola rejestracji/wyszukiwania) – wspólne dla
// konfiguracji pokoju, wyszukiwania i transportów. Etykiety i wartości z sieci – tylko
// textContent i value.
"use strict";

const HejkaForms = (() => {
  const { h } = Hejka;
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
    return { node: h("label", { class: "field" }, h("span", { class: f.required ? "required" : null }, label), input,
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

  return { render };
})();
