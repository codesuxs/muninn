# Foundation dependency review · 2026-12-24

Internal development on Linux amd64. This inventory records declared licenses, including test and build dependencies. Regenerate the lists from `cargo metadata --locked --format-version 1` (all resolved targets) and `pnpm licenses list --json` after a frozen install (installed platform). Group by license and direct manifest membership. Other platform binaries require review before extending support.

The upstream [LICENSE](../LICENSE) is MIT and remains unchanged. D02 records Apache-2.0 for planning. Resolve the intended distribution license with the owner before publication. Preserve attribution, license texts and applicable notices when packaging. Check bundled third-party code, source availability obligations and the actual shipped files before distribution. In particular, retain Unicode data notices, check ring's combined terms and webpki root data, and review MPL-covered Lightning CSS files if redistributing build tools. The browser bundle uses React, React DOM and Scheduler under MIT.

- The Compose reference pins PostgreSQL 17.12 on Debian Bookworm by digest. The image's /usr/share/doc/postgresql-17/copyright lists PostgreSQL and component terms. Debian packages have individual copyrights under /usr/share/doc. No image is bundled. Review OS package licenses, source obligations and image vulnerabilities before mirroring.
- The inline bird SVG and CSS are local. Fonts come from the OS. No downloaded UI assets. Playwright downloads Chrome for Testing, Headless Shell and FFmpeg separately. Retain the browser notices (including LICENSE.headless_shell) and review codec and binary terms before any redistribution.
- External tools include pnpm (MIT), just (CC0-1.0) and cargo-audit (Apache-2.0 OR MIT). Toolchains, runner, actions, browser and OS packages stay outside application deliverables. This inventory does not clear their redistribution.

## Cargo direct 4

**MIT**

axum@0.8.9, tokio@1.55.0, tower@0.5.3

**MIT OR Apache-2.0**

sqlx@0.9.1

## Cargo transitive 171

**(MIT OR Apache-2.0) AND Unicode-3.0**

unicode-ident@1.0.26, unicode-normalization@0.1.26, unicode-properties@0.1.5

**Apache-2.0**

sync_wrapper@1.0.2

**Apache-2.0 AND ISC**

ring@0.17.14

**Apache-2.0 OR BSL-1.0 OR MIT**

whoami@2.1.3

**Apache-2.0 OR ISC OR MIT**

rustls@0.23.49

**Apache-2.0 OR MIT**

atomic-waker@1.1.2, autocfg@1.5.2, cmov@0.5.4, ctutils@0.4.9, equivalent@1.0.3, event-listener@5.4.2, idna_adapter@1.2.2, indexmap@2.15.0, parking@2.2.1, pin-project-lite@0.2.19, utf8_iter@1.1.0, utf_types@1.0.0, zeroize@1.9.2

**Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT**

wasi@0.11.1+wasi-snapshot-preview1

**BSD-3-Clause**

subtle@2.6.1

**CDLA-Permissive-2.0**

webpki-roots@1.0.12

**ISC**

rustls-webpki@0.103.17, untrusted@0.9.0

**MIT**

atoi@2.0.0, axum-core@0.5.6, bytes@1.12.1, dotenvy@0.15.7, http-body-util@0.1.5, http-body@1.1.0, hyper-util@0.1.20, hyper@1.13.1, libredox@0.1.25, mio@1.2.6, redox_syscall@0.5.18, slab@0.4.12, synstructure@0.14.0, tokio-macros@2.7.2, tokio-stream@0.1.19, tower-layer@0.3.3, tower-service@0.3.3, tracing-attributes@0.1.32, tracing-core@0.1.37, tracing@0.1.45, zmij@1.0.23

**MIT AND BSD-3-Clause**

matchit@0.8.4

**MIT OR Apache-2.0**

allocator-api2@0.2.22, base64@0.22.1, bitflags@2.13.2, block-buffer@0.12.3, bumpalo@3.20.4, cc@1.15.0, cfg-if@1.0.5, chacha20@0.10.2, cpufeatures@0.3.2, crc-catalog@2.5.0, crc@3.4.0, crossbeam-queue@0.3.14, crossbeam-utils@0.8.23, crypto-common@0.2.2, digest@0.11.3, displaydoc@0.2.7, either@1.19.0, etcetera@0.11.0, find-msvc-tools@0.1.18, form_urlencoded@1.2.3, futures-channel@0.3.34, futures-core@0.3.34, futures-intrusive@0.5.0, futures-io@0.3.34, futures-sink@0.3.34, futures-task@0.3.34, futures-util@0.3.34, getrandom@0.2.17, getrandom@0.4.4, hashbrown@0.16.1, hashbrown@0.17.2, hashlink@0.11.1, heck@0.5.0, hex@0.4.3, hkdf@0.13.0, hmac@0.13.0, http@1.5.0, httparse@1.10.1, httpdate@1.0.3, hybrid-array@0.4.16, idna@1.1.0, itoa@1.0.18, js-sys@0.3.107, libc@0.2.192, lock_api@0.4.14, log@0.4.35, md-5@0.11.0, mime@0.3.17, num-traits@0.2.19, once_cell@1.21.4, parking_lot@0.12.5, parking_lot_core@0.9.12, percent-encoding@2.3.2, proc-macro2@1.0.107, quote@1.0.47, rand@0.10.5, rand_core@0.10.1, rustls-pki-types@1.16.0, rustversion@1.0.23, scopeguard@1.2.0, serde@1.0.230, serde_core@1.0.230, serde_derive@1.0.230, serde_json@1.0.157, sha2@0.11.3, shlex@2.0.1, smallvec@1.15.1, socket2@0.6.7, sqlx-core@0.9.1, sqlx-macros-core@0.9.1, sqlx-macros@0.9.1, sqlx-postgres@0.9.1, stable_deref_trait@1.2.1, syn@2.0.119, syn@3.0.6, thiserror-impl@2.0.24, thiserror@2.0.24, typenum@1.20.1, unicode-bidi@0.3.18, url@2.5.9, wasm-bindgen-macro-support@0.2.130, wasm-bindgen-macro@0.2.130, wasm-bindgen-shared@0.2.130, wasm-bindgen@0.2.130, web-sys@0.3.107, windows-link@0.101.0, windows-link@0.2.1, windows-sys@0.52.0, windows-sys@0.61.2, windows-targets@0.52.6, windows_aarch64_gnullvm@0.52.6, windows_aarch64_msvc@0.52.6, windows_i686_gnu@0.52.6, windows_i686_gnullvm@0.52.6, windows_i686_msvc@0.52.6, windows_x86_64_gnu@0.52.6, windows_x86_64_gnullvm@0.52.6, windows_x86_64_msvc@0.52.6

**MIT OR Apache-2.0 OR LGPL-2.1-or-later**

r-efi@7.2.0

**MIT/Apache-2.0**

stringprep@0.1.5

**Unicode-3.0**

icu_collections@2.4.0, icu_locale_core@2.4.0, icu_normalizer@2.4.0, icu_normalizer_data@2.4.0, icu_properties@2.4.0, icu_properties_data@2.4.0, icu_provider@2.4.0, litemap@0.8.3, potential_utf@0.1.6, tinystr@0.8.5, writeable@0.6.4, yoke-derive@0.8.4, yoke@0.8.4, zerofrom-derive@0.1.8, zerofrom@0.1.8, zerotrie@0.2.5, zerovec-derive@0.11.7, zerovec@0.11.9

**Unlicense OR MIT**

byteorder@1.5.1, memchr@2.8.3

**Zlib**

foldhash@0.2.0

**Zlib OR Apache-2.0 OR MIT**

objc2-core-foundation@0.3.2, objc2-system-configuration@0.3.2, tinyvec@1.13.3

## pnpm direct 13

**Apache-2.0**

@playwright/test@1.66.1, typescript@5.9.3

**MIT**

@tanstack/react-query@5.108.9, @tanstack/react-table@9.3.7, @tanstack/react-virtual@3.15.4, @types/react-dom@19.2.3, @types/react@19.2.14, eslint@10.17.0, react-dom@19.2.4, react@19.2.4, typescript-eslint@8.77.0, vite@8.4.5, vitest@5.1.2

## pnpm transitive 131

**Apache-2.0**

@eslint/config-array@0.23.7, @eslint/config-helpers@0.7.0, @eslint/core@1.2.1, @eslint/object-schema@3.0.5, @eslint/plugin-kit@0.7.3, @humanfs/core@0.19.2, @humanfs/node@0.16.8, @humanfs/types@0.15.0, @humanwhocodes/module-importer@1.0.1, @humanwhocodes/retry@0.4.3, detect-libc@2.1.2, eslint-visitor-keys@3.4.3, eslint-visitor-keys@5.0.1, expect-type@1.4.0, playwright-core@1.66.1, playwright@1.66.1

**BSD-2-Clause**

eslint-scope@9.1.3, espree@11.2.0, estraverse@5.3.0, esutils@2.0.3, uri-js@4.4.1

**BSD-3-Clause**

esquery@1.7.0, source-map-js@1.3.0

**BlueOak-1.0.0**

@isaacs/nonrecursive-glob-match@1.1.10, minimatch@11.0.22

**ISC**

flatted@3.6.1, glob-parent@6.0.2, isexe@2.0.0, picocolors@1.1.1, semver@7.8.6, which@2.0.2

**MIT**

@cacheable/memory@2.2.2, @cacheable/utils@2.5.2, @eslint-community/eslint-utils@4.10.1, @eslint-community/regexpp@4.12.4, @jridgewell/resolve-uri@3.1.3, @jridgewell/sourcemap-codec@1.6.0, @jridgewell/trace-mapping@0.3.31, @keyv/bigmap@1.3.1, @keyv/serialize@1.1.1, @oxc-project/types@0.163.0, @rolldown/binding-linux-x64-gnu@1.5.1, @rolldown/pluginutils@1.1.2, @tanstack/query-core@5.108.9, @tanstack/react-store@0.11.4, @tanstack/store@0.11.3, @tanstack/table-core@9.3.7, @tanstack/virtual-core@3.22.2, @types/chai@5.2.3, @types/deep-eql@4.0.2, @types/estree@1.0.11, @types/json-schema@7.0.15, @typescript-eslint/eslint-plugin@8.77.0, @typescript-eslint/parser@8.77.0, @typescript-eslint/project-service@8.77.0, @typescript-eslint/scope-manager@8.77.0, @typescript-eslint/tsconfig-utils@8.77.0, @typescript-eslint/type-utils@8.77.0, @typescript-eslint/types@8.77.0, @typescript-eslint/typescript-estree@8.77.0, @typescript-eslint/utils@8.77.0, @typescript-eslint/visitor-keys@8.77.0, @vitest/mocker@5.1.2, @vitest/spy@5.1.2, acorn-jsx@5.3.2, acorn@8.19.2, ajv@6.15.0, assertion-error@2.0.1, balanced-match@4.0.4, brace-expansion@5.1.6, cacheable@2.6.0, chai@6.3.0, cross-spawn@7.1.2, csstype@3.2.4, debug@4.4.3, deep-is@0.1.4, es-module-lexer@2.3.2, escape-string-regexp@4.0.0, estree-walker@3.0.3, fast-deep-equal@3.1.3, fast-json-stable-stringify@2.1.0, fast-levenshtein@2.0.6, fdir@6.5.0, file-entry-cache@11.1.7, find-up@5.0.0, flat-cache@6.1.25, hashery@1.5.1, hashery@3.0.6, hookified@1.15.1, hookified@3.3.1, ignore@5.3.2, ignore@7.0.18, imurmurhash@0.1.4, is-extglob@2.1.1, is-glob@4.0.3, json-schema-traverse@0.4.1, json-stable-stringify-without-jsonify@1.0.1, keyv@5.6.0, levn@0.4.1, locate-path@6.0.0, magic-string@1.5.3, ms@2.1.3, nanoid@3.3.20, natural-compare@1.4.0, obug@3.0.0, optionator@0.9.4, p-limit@3.1.0, p-locate@5.0.0, path-exists@4.0.0, path-key@3.1.1, picomatch@4.0.7, postcss@8.5.35, prelude-ls@1.2.1, punycode@2.3.1, qified@0.13.4, rolldown@1.5.1, scheduler@0.27.0, shebang-command@2.0.0, shebang-regex@3.0.0, std-env@4.3.0, tinybench@6.2.6, tinyexec@1.6.0, tinyglobby@0.2.17, ts-api-utils@2.5.0, type-check@0.4.0, use-sync-external-store@1.7.0, why-is-node-running@3.2.1, word-wrap@1.2.5, yocto-queue@0.1.0

**MPL-2.0**

lightningcss-linux-x64-gnu@1.33.0, lightningcss@1.33.0
