// Okno wizytówki: własna (edycja i zapis na serwerze) albo kontaktu (tylko odczyt).
"use strict";

const { invoke, listen, $, h, notice } = Hejka;
const appWindow = window.__TAURI__.window.getCurrentWindow();

const view = { target: null, accounts: [], card: null, saving: false, photos: [] };
let phone = null;
const own = () => view.target && !view.target.jid;
const fields = () => document.querySelectorAll("[data-f]");

function getPath(obj, path) {
  return path.split(".").reduce((o, k) => (o ? o[k] : undefined), obj);
}
function setPath(obj, path, value) {
  const keys = path.split(".");
  const last = keys.pop();
  keys.reduce((o, k) => (o[k] ??= {}), obj)[last] = value;
}

function fill(card) {
  view.card = card;
  // Role w konferencji, z której otwarto wizytówkę (sieć wtyczki, od 0.9.14) – tylko do odczytu.
  const roles = Array.isArray(card.roles) ? card.roles : [];
  $("#roles").value = roles.join(", ");
  $("#roles-row").hidden = !roles.length;
  for (const el of fields()) {
    const v = getPath(card, el.dataset.f);
    el.value = Array.isArray(v) ? v.join("\n") : (v ?? "");
  }
  view.photos = [];
  renderExtra();
  renderPhotos();
}

/** Pola własne sieci wtyczki (od 0.9.21); zmienialne tylko we własnej wizytówce. */
function renderExtra() {
  const { html, render, repeat } = Lit;
  const readonly = $("#card").classList.contains("readonly");
  const list = Array.isArray(view.card.extra) ? view.card.extra : [];
  // Klucz z wartością: nowa wizytówka zastępuje też to, co wpisano w polu.
  render(repeat(list, (e) => `${e.id}\n${e.value}`, (e) => html`<label>${e.label}
    <input data-extra=${e.id} .value=${e.value} ?readonly=${readonly || !e.editable}></label>`), $("#extra"));
}

/** Galeria zdjęć profilu (sieć wtyczki, od 0.9.21): zakładka pojawia się z pierwszym zdjęciem. */
function renderPhotos() {
  const { html, render, repeat } = Lit;
  const none = !view.photos.length;
  $("#photos-tab").hidden = none;
  const page = document.querySelector('[data-page="photos"]');
  if (phone) {
    page.hidden = none;
    page.previousElementSibling.hidden = none;
  } else if (none && !page.hidden) document.querySelector('[data-tab="main"]').click();
  render(repeat(view.photos, (p) => p.index, (p) => html`<button type="button" class="photo-item"
    title=${p.label || tr("Powiększ")} @click=${() => openPhoto(p)}>
    <img src=${p.src} alt=${p.label || tr("Zdjęcie {number}", { number: p.index + 1 })}></button>`), $("#photos"));
}

function openPhoto(p) {
  const { html, render } = Lit;
  const box = $("#photo-view");
  render(html`<button type="button" title=${tr("Zamknij")} @click=${() => box.close()}>
    <img src=${p.src} alt=${p.label || ""}></button>${p.label ? html`<p>${p.label}</p>` : null}`, box);
  box.showModal();
}

function collect() {
  const card = { home: {}, work: {} };
  for (const el of fields()) {
    const v = el.dataset.f === "emails" ? el.value.split("\n").map((s) => s.trim()).filter(Boolean) : el.value;
    setPath(card, el.dataset.f, v);
  }
  const extra = (view.card.extra || []).filter((e) => e.editable).map((e) => {
    const el = document.querySelector(`[data-extra="${CSS.escape(e.id)}"]`);
    return { ...e, value: el ? el.value : e.value };
  });
  if (extra.length) card.extra = extra;
  return card;
}

function accountJid(id) {
  const a = view.accounts.find((x) => x.id === id);
  return a ? a.jid : "";
}

async function show(target) {
  view.target = target;
  // Sieć z wtyczki: etykieta loginu sieci (np. „Numer GG”); własna wizytówka do zapisu tylko
  // w sieci z funkcją `vcard` (API 3), awatar – Jabber i sieć z funkcją `avatar`.
  await Hejka.protocolsReady;
  const p = Hejka.protocolOf(target.jid || accountJid(target.account));
  const saves = !p || (p.api >= 3 && Hejka.hasFeature(p, "vcard"));
  $("#jid-label").textContent = p ? p.login.label : tr("Jabber ID");
  const readonly = !own() || !saves;
  $("#card").classList.toggle("readonly", readonly);
  for (const el of fields()) el.readOnly = readonly;
  $("#ok").textContent = readonly ? tr("Zamknij") : "OK";
  $("#cancel").hidden = readonly;
  $("#account-pick").hidden = !own() || view.accounts.length < 2;
  $("#account").value = String(target.account);
  $("#jid").value = target.jid || accountJid(target.account);
  appWindow.setTitle(tr("Wizytówka - {jid}", { jid: $("#jid").value })).catch(() => {});
  // Awatar z pamięci awatarów programu (XEP-0153/0084); własny – „Zmień awatar…” otwiera edytor.
  $("#photo-change").hidden = readonly || Boolean(p && !Hejka.hasFeature(p, "avatar"));
  Hejka.fillAvatar($("#photo"), $("#jid").value);
  showBanner(p, target.jid);
  fill({});
  if (phone) phone.render(readonly);
  request();
}

/** Obrazek tła osoby sieci wtyczki (od 0.9.14): obrazek rodzaju `banner` w pamięci awatarów
 * (`<id>@banners.<domena sieci>`); brak – bez paska. */
async function showBanner(p, jid) {
  const el = $("#banner");
  el.hidden = true;
  const at = (jid || "").indexOf("@");
  if (!p || at < 1) return;
  await Hejka.fillAvatar(el, `${jid.slice(0, at)}@banners.${jid.slice(at + 1)}`);
  el.hidden = el.classList.contains("empty");
}

async function request() {
  $("#wait").hidden = false;
  try {
    await invoke("vcard_request", { account: view.target.account, jid: view.target.jid, room: view.target.room || null });
  } catch (e) {
    $("#wait").hidden = true;
    notice(e);
  }
}

listen("vcard", ({ account, jid, card }) => {
  if (!view.target || account !== view.target.account || (jid || null) !== (view.target.jid || null)) return;
  $("#wait").hidden = true;
  fill(card);
});

listen("vcard-photo", ({ account, jid, index, label, src }) => {
  if (!view.target || account !== view.target.account || (jid || null) !== (view.target.jid || null)) return;
  view.photos = [...view.photos.filter((p) => p.index !== index), { index, label, src }].sort((a, b) => a.index - b.index);
  renderPhotos();
});

listen("vcard-saved", (account) => {
  if (view.saving && view.target && account === view.target.account) appWindow.close();
});
listen("vcard-target", show);

document.querySelectorAll("[data-tab]").forEach((t) => t.addEventListener("click", () => {
  document.querySelectorAll("[data-tab]").forEach((x) => x.classList.toggle("active", x === t));
  document.querySelectorAll("[data-page]").forEach((p) => { p.hidden = p.dataset.page !== t.dataset.tab; });
}));

$("#account").addEventListener("change", () => show({ account: Number($("#account").value), jid: null }));
$("#grab").addEventListener("click", request);
$("#photo-change").addEventListener("click", () =>
  invoke("open_avatar_editor", { account: view.target.account }).catch(notice));
$("#cancel").addEventListener("click", () => appWindow.close());
$("#ok").addEventListener("click", async () => {
  if ($("#card").classList.contains("readonly")) return appWindow.close();
  try {
    view.saving = true;
    await invoke("vcard_publish", { account: view.target.account, card: collect() });
  } catch (e) {
    view.saving = false;
    notice(e);
  }
});
document.addEventListener("keydown", (ev) => { if (ev.key === "Escape" && !$("#photo-view").open) appWindow.close(); });


// ------------------------------------------------------------------ układ telefonu (etap 12d R4)
// Karta na cały ekran: wszystkie zakładki jedna pod drugą (nagłówki sekcji), wybór konta przy własnej wizytówce,
// w pasku „Zapisz” (tylko własna, edytowalna) i „Pobierz dane z serwera”. Te same pola i ten sam zapis co na komputerze.
function mobileLayout() {
  const M = Hejka.m;
  const mv = M.view();
  const card = $("#card");
  const names = Object.fromEntries([...document.querySelectorAll("#tabs [data-tab]")]
    .map((b) => [b.dataset.tab, b.textContent.trim()]));
  for (const page of card.querySelectorAll("section.page")) {
    page.hidden = false;
    page.before(h("h2", { class: "m-section" }, names[page.dataset.page] || ""));
  }
  const level = mv.push({ title: tr("Wizytówka"), body: [$("#account-pick"), $("#wait"), h("div", { class: "m-card-form" }, card)] });
  phone = {
    render(readonly) {
      level.setTitle(own() ? tr("Moja wizytówka") : tr("Wizytówka"));
      level.actions = [
        readonly ? null : { icon: "save", label: tr("Zapisz"), run: () => $("#ok").click() },
        { icon: "refresh", label: tr("Pobierz dane z serwera"), run: () => $("#grab").click() },
      ].filter(Boolean);
      level.refresh();
    },
  };
  renderPhotos();
}
Hejka.m.whenActive(mobileLayout);

(async () => {
  try {
    view.accounts = await invoke("accounts_list");
  } catch (e) {
    notice(e);
  }
  // Lista kont – szablon Lit (lit.js).
  const { html, render, repeat } = Lit;
  render(repeat(view.accounts, (a) => a.id, (a) => html`<option value=${a.id}>${a.jid}</option>`), $("#account"));
  const t = await invoke("vcard_target").catch(() => null);
  if (t) show(t);
})();
