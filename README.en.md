<p align="center">
  <a href="https://hejka-im.github.io/en/"><img src="docs/readme/baner-en.webp" alt="Hejka IM – the messenger that remembers what a good one looked like. Jabber/XMPP for Windows, Linux and Android." width="100%"></a>
</p>

<p align="center"><a href="README.md">Polski</a> · <b>English</b></p>

<p align="center">
  <a href="https://github.com/sdorpl/Hejka-IM/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/sdorpl/Hejka-IM?style=flat-square&label=release&labelColor=23283a&color=ffd600"></a>
  <a href="https://github.com/sdorpl/Hejka-IM/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/sdorpl/Hejka-IM/total?style=flat-square&label=downloads&labelColor=23283a&color=2f5f96"></a>
  <a href="LICENSE"><img alt="License: GPL-3.0" src="https://img.shields.io/badge/license-GPL--3.0-2f5f96?style=flat-square&labelColor=23283a"></a>
</p>

<p align="center">
  <a href="https://github.com/sdorpl/Hejka-IM/releases/latest"><b>Download</b></a> · <a href="https://hejka-im.github.io/en/">Website</a> · <a href="https://hejka-im.github.io/assets/film/hejka-im.mp4">Video (1 min, in Polish)</a> · <a href="#add-ons">Add-ons</a> · <a href="#for-developers">For developers</a>
</p>

**Hejka!** 👋 (That is “hi” in Polish.) Hejka IM is a free messenger with a classic contact list, status messages, emoticons and skins,
modelled on AQQ 3.0, a Polish messenger. Underneath runs modern XMPP: voice and video calls, OMEMO encryption
and the same chats on all your devices.

XMPP is an open network where you choose your own server, just like with email. You can talk to anyone who has a Jabber/XMPP
account, whichever app they use.

## What it offers

<table>
<tr>
<td width="50%" valign="top">

<img src="docs/readme/ikony/message.svg" width="40" height="40" alt="">

**Chats**<br>
Tabs, quotes, reactions, and correcting or retracting messages. You can see whether a message was delivered and read.

</td>
<td width="50%" valign="top">

<img src="docs/readme/ikony/rooms.svg" width="40" height="40" alt="">

**Rooms**<br>
Group chats with a participant list, a topic and a browser for the rooms on a server.

</td>
</tr>
<tr>
<td width="50%" valign="top">

<img src="docs/readme/ikony/call-video.svg" width="40" height="40" alt="">

**Voice and video calls**<br>
Call all of a contact’s devices or just one. Try your microphone and camera in the settings first.

</td>
<td width="50%" valign="top">

<img src="docs/readme/ikony/transfers.svg" width="40" height="40" alt="">

**Files, photos and recordings**<br>
Photo previews, a gallery and voice messages. GPS location and other metadata are removed from photos before sending.

</td>
</tr>
<tr>
<td width="50%" valign="top">

<img src="docs/readme/ikony/privacy.svg" width="40" height="40" alt="">

**OMEMO encryption**<br>
End to end: one-to-one chats, members-only rooms and files. You confirm device fingerprints in a separate window.

</td>
<td width="50%" valign="top">

<img src="docs/readme/ikony/account.svg" width="40" height="40" alt="">

**Many accounts and devices**<br>
Up to 32 accounts at once. A chat started on your phone is on your computer too.

</td>
</tr>
<tr>
<td width="50%" valign="top">

<img src="docs/readme/ikony/history.svg" width="40" height="40" alt="">

**History and search**<br>
Chats are saved on your device, and you can search the whole history.

</td>
<td width="50%" valign="top">

<img src="docs/readme/ikony/notify.svg" width="40" height="40" alt="">

**Notifications**<br>
Unread chats, RSS and Atom feeds and new IMAP mail in one view.

</td>
</tr>
</table>

> [!NOTE]
> In rooms, OMEMO works only where entry is limited to members and their addresses are visible. Reactions, retractions and
> read receipts are not encrypted. The newer OMEMO 2 is not supported. The interface is in Polish and English
> (Ustawienia → Język). Current progress: [`docs/PLAN.md`](docs/PLAN.md) (in Polish).

## Skins

Eight built-in skins, custom colours, and emoticon and sound sets. A new skin applies at once. Prefer your system’s look? Hejka IM can follow its colours, and on Windows the Acrylic and Mica effects too.

<p align="center"><img src="docs/readme/skorki.webp" alt="The contact list in the eight built-in skins" width="100%"></p>

## On your phone

An Android app that stays connected in the background. The screenshots show the new phone interface (experimental), which you turn on in the settings.

<p align="center"><img src="docs/readme/telefon.webp" alt="Hejka IM on Android: contacts, a chat, a room, notifications and emoticons" width="100%"></p>

## Download

All packages are in the **[latest release](https://github.com/sdorpl/Hejka-IM/releases/latest)**, together with SHA-256 checksums.

| System | File | How to install |
|---|---|---|
| **Windows** 10, 11 | `…-setup.exe` or `.zip` | an installer, or a single program file that needs no installation |
| **Debian, Ubuntu, Mint** | `.deb` | `sudo apt install ./hejka-im_<version>_amd64.deb` |
| **Fedora** | `.rpm` | `sudo dnf install ./hejka-im-<version>-1.x86_64.rpm` |
| **Other Linux systems** | `.AppImage` or `.tar.gz` | `chmod +x Hejka-IM_<version>_amd64.AppImage`, then run it |
| **Android** | `…_arm.apk` | open the file on your phone (`…_x86_64.apk` is for the emulator) |

Desktop versions are 64-bit (x86_64). On Linux, voice and video calls need GStreamer.

## Add-ons

An add-on is a single `.hjk` file. Open it or drop it on the program window, and Hejka IM first shows which permissions it
asks for. The packages are attached to the [release](https://github.com/sdorpl/Hejka-IM/releases/latest).

- **Other networks:** Gadu-Gadu, IRC, Discord and EmLan (local network chat) in the same contact list.
- **Tools:** Macros (Makra) and sending files through Gofile.
- **Your own:** make a skin from a few colours in one file, or a plugin in JavaScript with no compiling. See the
  [skin guide](https://hejka-im.github.io/skorki.html), the [API reference](https://hejka-im.github.io/sdk.html)
  and [Hejka-IM-SDK](https://github.com/sdorpl/Hejka-IM-SDK) (all in Polish).

## For developers

The core is written in Rust, the windows use Tauri 2. On Linux you need Rust (1.88 or newer) and the Tauri libraries ([list](docs/BUDOWA.md#budowa), in Polish):

```bash
git clone https://github.com/sdorpl/Hejka-IM.git
cd Hejka-IM
cargo build --release -p hejka-app   # the program: target/release/hejka-im
cargo test
```

The documentation is in Polish:

| Document | What it covers |
|---|---|
| [`docs/BUDOWA.md`](docs/BUDOWA.md) | requirements, packages for each system, test servers, code layout, user data |
| [`docs/PLAN.md`](docs/PLAN.md) | progress and next stages |
| [`docs/ANALIZA.md`](docs/ANALIZA.md) | notes on how the windows behave |
| [`docs/DODATKI.md`](docs/DODATKI.md) | package and skin format |

Found a bug or have an idea? [Open an issue](https://github.com/sdorpl/Hejka-IM/issues), in Polish or English.

## License

GPL-3.0-or-later ([`LICENSE`](LICENSE)). OMEMO encryption uses libsignal (AGPL-3.0-only), so the program as a whole is covered by the
terms of AGPL-3.0 (GPL-3.0 §13 allows this combination). Feature icons: [Flat Color Icons](https://github.com/icons8/flat-color-icons) (Icons8, MIT) and [Phosphor](https://phosphoricons.com) (MIT).
