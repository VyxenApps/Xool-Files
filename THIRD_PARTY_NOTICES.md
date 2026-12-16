# Third-party notices

The source code for the following libraries is included in `vendor/`. Both retain their upstream metadata and Apache 2.0 license notices. Changes made for Xool Files are identified in the affected source files.

| Library | Version | Included license |
| --- | --- | --- |
| GPUI | 0.2.2 | [Apache 2.0](vendor/gpui/LICENSE-APACHE) |
| GPUI Component | 0.5.1 | [Apache 2.0](vendor/gpui-component/LICENSE-APACHE) |

The local changes cover the initial window presentation in GPUI and transparent backgrounds and partial text selection in GPUI Component.

Cargo downloads the remaining dependencies. Their versions and sources are listed in `Cargo.lock`. Each dependency remains subject to its own license.

## GitHub Octicons

The About link uses [mark-github-16.svg](https://github.com/primer/octicons/blob/main/icons/mark-github-16.svg) from GitHub Octicons, embedded as `assets/github-mark.svg`.

MIT License

Copyright (c) 2026 GitHub Inc.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:
The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.
THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## Symphonia audio libraries

The Windows executable uses the following Symphonia packages under the [Mozilla Public License 2.0](https://www.mozilla.org/MPL/2.0/). The links provide the source for the versions used in this build.

- [symphonia 0.5.5](https://docs.rs/crate/symphonia/0.5.5/source/)
- [symphonia-bundle-flac 0.5.5](https://docs.rs/crate/symphonia-bundle-flac/0.5.5/source/)
- [symphonia-bundle-mp3 0.5.5](https://docs.rs/crate/symphonia-bundle-mp3/0.5.5/source/)
- [symphonia-codec-aac 0.5.5](https://docs.rs/crate/symphonia-codec-aac/0.5.5/source/)
- [symphonia-codec-pcm 0.5.5](https://docs.rs/crate/symphonia-codec-pcm/0.5.5/source/)
- [symphonia-codec-vorbis 0.5.5](https://docs.rs/crate/symphonia-codec-vorbis/0.5.5/source/)
- [symphonia-core 0.5.5](https://docs.rs/crate/symphonia-core/0.5.5/source/)
- [symphonia-format-isomp4 0.5.5](https://docs.rs/crate/symphonia-format-isomp4/0.5.5/source/)
- [symphonia-format-mkv 0.5.5](https://docs.rs/crate/symphonia-format-mkv/0.5.5/source/)
- [symphonia-format-ogg 0.5.5](https://docs.rs/crate/symphonia-format-ogg/0.5.5/source/)
- [symphonia-format-riff 0.5.5](https://docs.rs/crate/symphonia-format-riff/0.5.5/source/)
- [symphonia-metadata 0.5.5](https://docs.rs/crate/symphonia-metadata/0.5.5/source/)
- [symphonia-utils-xiph 0.5.5](https://docs.rs/crate/symphonia-utils-xiph/0.5.5/source/)
