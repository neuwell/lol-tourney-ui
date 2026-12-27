# Third-party notices

The MIT License in [LICENSE](LICENSE) covers this repository's own code. The
software and content below keep their own licenses and terms.

## Riot Games

LOL TOURNEY UI isn't endorsed by Riot Games and doesn't reflect the views or
opinions of Riot Games or anyone officially involved in producing or managing
Riot Games properties. Riot Games, and all associated properties are
trademarks or registered trademarks of Riot Games, Inc.

The app reads game data from the League of Legends client (Live Client Data
API, League Client API) and loads images from Riot's Data Dragon and from
Community Dragon at run time. None of that content is part of this
repository or of the app's installers, and none of it is covered by the MIT
License. Use it as Riot's [Legal Jibber Jabber](https://www.riotgames.com/en/legal)
and the Riot Developer Portal policies allow (free for the community; no paid
access to it).

## FFmpeg (bundled with the Windows app)

The Windows installer ships `ffmpeg.exe`, run as a separate program for the
replay recorder. It is Gyan Doshi's "essentials" build of FFmpeg 9.1,
licensed under the **GNU General Public License v3** (it includes GPL
components such as libx264). Its license text is installed next to the app
(`licenses/FFMPEG-LICENSE.txt`).

- Build used: https://github.com/GyanD/codexffmpeg/releases/tag/9.1
  (`scripts/fetch-ffmpeg.mjs` checks its SHA-256)
- FFmpeg source: https://ffmpeg.org/download.html (release 9.1)
- The build's other components and their sources are listed on
  https://www.gyan.dev/ffmpeg/builds/

The app's own code does not link to FFmpeg; the MIT License of this
repository is unaffected.

## Libraries

Rust crates (`app/src-tauri/Cargo.lock`) and npm packages (`app/yarn.lock`)
are under permissive licenses, mainly MIT and Apache-2.0, and also BSD, ISC,
Zlib, Unicode-3.0 and the like. A few (`cssparser`, `selectors`,
`webpki-roots` and others in Tauri's tree, and `lightningcss` used at build
time only) are under MPL-2.0, which applies to those files only; they are
used unmodified. `caniuse-lite` (CC-BY-4.0) is used at build time only.
Each library's license is in its package.

## Fonts

Cinzel, Noto Sans JP and Roboto Mono are bundled with the app, as
packaged in the `@fontsource-variable` npm packages, under the SIL Open Font License
1.1. They are not part of this repository. Their license texts are served by
the app and included in it (`app/public/licenses/`).
