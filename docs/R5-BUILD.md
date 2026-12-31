<!-- SPDX-License-Identifier: MIT -->
<!-- SPDX-FileCopyrightText: 2026 R5OS Contributors -->

# Building libr5servo

> These are R5's own notes, copied from `distro/servo/BUILD.md` in the R5 repository as of merge `0c0f50181c`. Paths such as `distro/servo/` and `~/r5os/` name R5's tree and R5's build machine; in this repository `distro/servo/` is the top directory. To build outside R5, read [BUILDING.md](BUILDING.md).

This is the instruction for the next agent. Do not ask where the trees are. Do not invent a second build.

`scripts/build-r5servo.sh` is the only recipe. It does not write the shared Haiku tree, it does not run jam, and it does not install the library into an image. Job cap: `-j4`.

## For the next agent

Work on branch `servo-proof` in the worktree `C:\<projects>\R5OS-servo-proof` (WSL: `/mnt/c/<projects>/R5OS-servo-proof`). Leave `C:\<projects>\R5OS` alone. That checkout is dirty and is not this branch.

From WSL, not from PowerShell (`&&` is rejected there):

```sh
cd /mnt/c/<projects>/R5OS-servo-proof
sed -i 's/\r$//' scripts/build-r5servo.sh scripts/run-r5servo-qemu.sh
scripts/build-r5servo.sh
```

The script downloads a missing third-party tree from the pinned crates.io tarball and applies `distro/servo/patches/`. One line per patch, saying why, is `distro/servo/patches/WHY`. An existing tree is left in place. `R5_SERVO_REFRESH_PATCHES=1` replaces it, and that rebuilds SpiderMonkey. Rust 1.99.1, LLVM, the Haiku cross compiler, and `servo.image` are still only on this machine. The script stops and names the path if one of those is missing.

After a successful `BUILD_OK`, strip before copying onto an image. An unstripped library is about 634M; stripped it is about 144M.

```sh
~/r5os/haiku/generated.x86_64/cross-tools-x86_64/bin/x86_64-unknown-haiku-strip \
  --strip-unneeded ~/r5os/servo-build/r5servo-out/libr5servo.so
```

Boot, on a private copy of the proof image. This does not call `scripts/run-qemu-r5.sh` and it does not stop another session's QEMU. It refuses only when a guest named `r5-servo-proof` is already running.

```sh
SECONDS_UP=360 scripts/run-r5servo-qemu.sh
```

Do not set `LIBRARY_PATH` in the guest. On Haiku that replaces the default search path, and then `libbe.so` is not found. `non-packaged/lib` is already on the default path.

Do not add `libr5servo.so` to an image list, What's new, or `distro/BUILD`. Do not commit `.vendor`, `.cargo`, `target`, `cc.sh`, the patched trees, or `mozjs-sys`.

## What is in git

| Path | What it is |
|---|---|
| `distro/servo/BServoView.h`, `BServoView.cpp` | The view. Round 1 swaps the base class to Aomi's `BWebContentView` and deletes the copied message codes. |
| `distro/servo/r5_servo_abi.h` | Private C ABI. Not an Aomi header. |
| `distro/servo/r5-servo-test.cpp` | One window. `R5_SERVO_PROOF=1` loads a red `data:` document, then `https://http2.pro/api/v1`. |
| `distro/servo/engine/` | Rust staticlib `r5servo`. `Cargo.toml`, `Cargo.lock`, `src/` (`lib.rs`, `blocker.rs`), `build.rs`. |
| `scripts/build-r5servo.sh` | Rebuild. |
| `scripts/run-r5servo-qemu.sh` | Private QEMU boot. |
| `distro/rest/src/system/runtime_loader/elf_tls.cpp` | `get_tls_address()` returns the static initial-exec image. Servo needs it. The proof image was not rebuilt with this change. |

## What stays on this machine

`SERVO_SRC` defaults to `~/r5os/servo-build`. None of this is in git.

| Path | What it is |
|---|---|
| `rust/` | Rust 1.99.1. `RUSTUP_HOME` is `rust/rustup`, `CARGO_HOME` is `rust/cargo`. Cargo is `cargo +1.99.1`. |
| `llvm/lib` | `LIBCLANG_PATH` for bindgen. |
| `mozjs-sys`, `surfman`, `ipc-channel`, `gaol`, `servo-fonts`, `servo-fonts-traits`, `servo-script`, `servo-net`, `servo-layout`, `webrender`, `stylo_static_prefs` | Patched trees. Not git repos. Missing ones are recreated from crates.io plus `distro/servo/patches/`. The recipe rewrites `[patch]` to these absolute paths so cargo reuses the SpiderMonkey it already built. |
| `target/` | Cargo target dir. About 16G once SpiderMonkey is built. |
| `r5servo-engine/` | Staged copy of `distro/servo/engine` with absolute patch paths. The script deletes and rewrites it. |
| `r5servo-out/libr5servo.so`, `r5servo-out/r5-servo-test` | The products. |
| `r5servo-build.log` | Build log. |
| `bindgen-clang-args.txt` | Extra clang args for bindgen. |
| `servo.image` | The proof image (about 2G, from 26 Nov 2026 00:29 Europe/Amsterdam). Do not boot `haiku/generated.x86_64/r5-os.image` for this. |
| `r5servo-proof.image` | Private copy made by the QEMU script. |
| `r5servo-qemu.log`, `r5servo-serial.log` | Boot log and serial log. The guest log on the image is `/boot/home/r5-servo.log`. |

The Haiku tree used only for the cross compiler is `~/r5os/haiku`. The compiler is `generated.x86_64/cross-tools-x86_64/bin/x86_64-unknown-haiku-g++` (and `gcc`, `ar`, `strip`). `bfs_shell` is `generated.x86_64/objects/linux/x86_64/release/tools/bfs_shell/bfs_shell`.

Rebuilding Rust or SpiderMonkey from nothing, only when those trees are gone: `SERVO_SRC/build-hello.sh`, then `build-mozjs.sh`, then `build-servo.sh`, then `scripts/build-r5servo.sh`. A normal change of `lib.rs` or `BServoView.cpp` does not need that.

## Pins

| Piece | Pin |
|---|---|
| Rust | 1.99.1, `cargo +1.99.1 build -Zbuild-std=std,panic_unwind,panic_abort --target x86_64-unknown-haiku` |
| Servo | crates.io `servo` 0.9.0, default features off, `js_jit`, `bundled`, `aws-lc-rs` (TLS crypto provider) and `harfrust` (text shaper) on |
| SpiderMonkey | `mozjs_sys` 153.8.0-0, built from source (`MOZJS_FROM_SOURCE=1`) |
| surfman | 0.14.0, patched tree |
| ipc-channel | 0.23.1, patched tree |
| gaol | 0.2.1, patched tree |
| servo-fonts / servo-fonts-traits / servo-script / servo-net | 0.9.0, patched trees |
| freetype-sys | 0.23.0, feature `bundled` |

SpiderMonkey's `include_next <zlib.h>` needs the vendored header of `libz-sys` under `CARGO_HOME`, in the version `engine/Cargo.lock` names. The script exports that include path. The Haiku sysroot has `libz.so` and no header.

## Patches, and why

Each file in `distro/servo/patches/` applies with `patch -p1` on the unpacked crates.io tarball of the pinned version. `distro/servo/patches/WHY` is one line per file. The script fetches `https://static.crates.io/crates/<crate>/<crate>-<version>.crate` when the tree is missing.

- **mozjs_sys 153.8.0-0.** SpiderMonkey's configure does not know Haiku, a few POSIX files need it, and bindgen's host libclang must be pointed at the Haiku C++ headers (`R5_BINDGEN_CLANG_ARGS_FILE`).
- **surfman 0.14.0.** Haiku EGL is Mesa's surfaceless platform. The only config is 8/8/8/8 and it has no 24-bit depth or 8-bit stencil, so the context request drops those two. `LIBGL_ALWAYS_SOFTWARE` is left set, so `GALLIUM_DRIVER=zink` reaches Lavapipe. The hardware adapter is the low-power one, so a single GPU is not asked for `DRI_PRIME=1`. There is no native window; the widget's size becomes a pbuffer.
- **ipc-channel 0.23.1.** Haiku has no `memfd`. The in-process backend is the one Android uses.
- **gaol 0.2.1.** Haiku has no sandbox. A profile cannot be built; the child is not jailed.
- **servo-fonts 0.9.0.** Haiku is not in the Linux font list. The build uses the bundled FreeType the Android target already uses, so it does not look for a host `freetype` pkg-config file.
- **servo-fonts-traits 0.9.0.** The font-file identifier is the Unix path code, and Haiku was not in that cfg.
- **servo-script 0.9.0.** `navigator.platform` has no Haiku string, so the script crate did not build for that target.

`HOST_CC` stays the Linux gcc; the cross compiler is not the host compiler.

The shared library is Haiku g++ around the Rust staticlib, with `--whole-archive` and `--allow-multiple-definition` (two copies of lz4). A cdylib hid the C++ symbols. NEEDED libraries: `libstdc++`, `libbe`, `libtracker` (BFilePanel for a page's file upload), `libz`, `libbsd`, `libgcc_s`, `libroot`, `libnetwork`. Mesa `libGL` is opened at runtime.

The first document has to be the web view's initial URL. Creating the engine on `about:blank` and then calling `load()` drops the real document. `LoadURL` from the application thread locks the window before it reads the size.

Destroying the GL context aborts in `eglDestroyImageKHR`. Since 0.8.0-3, `r5_servo_destroy()` frees the engine and its frame and puts the context in a pool; the next tab reuses it, so closing tabs no longer leaks. Since 0.8.0-4 the tabs of one window share one context (`r5_servo_create_sharing()`): Servo keeps one painter, with its own WebRender, worker threads and compiled shaders, per rendering context, so a tab with a context of its own compiled every shader again (minutes on Lavapipe). Only one tab per window is visible (`r5_servo_set_visible()`), and a hidden tab is not read back. A context goes back to the pool when the last tab that uses it is destroyed. A new window still starts its own painter. Since 0.8.0-5 no user name or password leaves the library in an address, a history entry, an event or a log line (`shown_url()`, `shown_text()`); a select list, file chooser or context menu the page closed itself no longer takes a late answer (`hide_embedder_control`); a crashed page stops the tab's progress and logs the reason (`notify_crashed`, Servo shows its own crash page). With `R5_SERVO_DEBUG` set the library logs engines, visibility and the first frames (tests only). The build runs `cargo --locked` with the `Cargo.lock` in git. Since 0.8.0-7 a page's console lines reach the program (`R5_EV_CONSOLE`), a page with a beforeunload handler asks before it is left (`R5_EV_DIALOG` kind 4, `Pending::Unload`), a navigation to an address that is not a web page (`mailto:`, `tel:`) or to a file Servo has no viewer for (by its ending: archives, packages, PDF, office files, audio and video) is refused and reported (`R5_EV_EXTERNAL`, `R5_EV_DOWNLOAD`) so the program hands it on, and `r5_servo_set_theme()` and `r5_servo_set_scale()` pass R5's light or dark mode and font scale to the page (`notify_theme_change()`, `set_hidpi_scale_factor()`). Every page gets a stand-in for `Element.animate()` (`ANIMATE_FALLBACK`, a user script through `UserContentManager`) while Servo's Web Animations API is a skeleton behind an off preference: a Svelte 5 component with a transition waits for a finish event that never came. DPG Media's cookie wall on tweakers.net uses one; with the stand-in its question still did not appear in QEMU, so a second cause remains.

0.9.0-7: the library no longer names the folders of the computer that built it (`--remap-path-prefix` for Rust, `-ffile-prefix-map` for C and C++). Nothing else changed.

0.9.0-6: two fingers that move apart enlarge the page (pinch zoom). R5 sends `B_PINCH_CHANGED` (`Input.h`) for two fingers on a touch screen or a touchpad to a view that asks with `B_PINCH_EVENTS`; `r5_servo_input_message()` passes it to `r5_servo_pinch()`, which uses Servo's `WebView::adjust_pinch_zoom()`. That multiplies the zoom of the last frame, and of several calls before one frame only the last one counts, so each call asks for the whole step from the zoom of the last frame. A finger that scrolls says how far it moved in `be:wheel_pixel_delta_x` and `_y`, and the page moves exactly that far. Aomi asks for pinches only when the library has `r5_servo_pinch`. On Haiku nothing changes: it sends neither.

0.9.0-5: Servo 0.9 draws no scrollbars (servo-layout: "we don't have a scrollbar yet"; servo/servo#41341), so the program draws them. After each new frame, and once more 200 ms later, the engine reads the page's `scrollX`, `scrollY`, the scrolling element's `scrollWidth` and `scrollHeight`, `innerWidth` and `innerHeight` with JavaScript and reports them as `R5_EV_SCROLL` (24) when they changed; `r5_servo_scroll_to()` scrolls the page when the program's scrollbar moves. With `R5_SERVO_DEBUG` set, every wheel event logs `r5-servo wheel` and what the page did with it (`r5-servo wheel-handled`, Servo scrolls unless that says `DefaultPrevented`), and every new position logs `r5-servo scroll`. A touchpad's two-finger scroll uses the fractions R5's input_server sends between whole steps (`be:wheel_precise_delta_x` and `_y`), so the page follows the fingers, and a wheel message that moves nothing (the gesture's start and end) is not passed to the page.

0.9.0-4: a `<style>` added to a shadow root after its first layout is applied (Servo flushed a shadow root's sheets only when the shadow root was attached; DPG Media's consent dialog on tweakers.net, a Svelte component in a shadow root, was laid out unstyled below the page). New connections try the other address family after 250 ms (happy eyeballs; Servo turns it off, so a host with IPv6 addresses on a network where IPv6 goes nowhere cost seconds per new connection). With `R5_SERVO_DEBUG` set, each new connection logs its TCP and TLS time on stderr. Both are in `patches/` (see `patches/WHY`).

0.9.0-3: All of servoshell 0.9.0's experimental preferences are on (the owner's choice; WebGPU, WebGL2 and `crypto.subtle` have no effect because the `webgpu`, `webgl` and `subtlecrypto` features are not built; `webgl` needs ANGLE's shader translator (`mozangle`) ported, r5os#5347). `dom_navigator_protocol_handlers_enabled` is one of them: `navigator.registerProtocolHandler()` reaches the program as `R5_EV_DIALOG` kind 10, answered with `r5_servo_control_answer()` (no answer is a no); the program keeps the list. `window.moveTo()` and `resizeTo()` arrive as `R5_EV_MOVE_TO` and `R5_EV_RESIZE_TO`, and `r5_servo_set_screen()` gives `window.screen`, `screenX` and `outerWidth` the real screen and window. A content blocker (`engine/src/blocker.rs`) checks every load except the page itself against rules in the Adblock Plus syntax that `r5_servo_set_content_filter()` sets (network rules only; element hiding, regular expressions and rules with options it does not know, such as `domain=`, are left out, so no rule is applied wider than written). `r5_servo_add_user_script()` and `r5_servo_clear_user_scripts()` run the person's own scripts at the start of every page.

0.9.0-2: CSS masking (below); `dom_intersection_observer_enabled` on (Servo keeps it off as experimental; nos.nl stopped with "IntersectionObserver is not defined"); every page console line, including uncaught script errors ("Error at <file>:<line>:<column> <message>"), also goes to stderr as `[console <level>] ...`, from the WebView delegate and from a `ServoDelegate` for lines without a WebView.

CSS masking (servo/servo#41579, R5 issue #5291): Servo 0.9.0 does not parse `mask-image` and draws no mask, so Wikipedia's icons, a dark box shaped by a mask, were black squares. `stylo_static_prefs` turns `layout.css.masking.enabled` on; `servo-layout` masks the stacking context of an element with one `mask-image` layer (raster or SVG, `alpha` or `match-source`, one tile) with a WebRender image mask; `webrender` takes the mask from the image's alpha instead of its red channel. Several layers, gradients, `luminance`, a tiling layer and an image that cannot load stay unmasked; while the image loads the element is hidden.

0.9.0-1 is Servo 0.9.0 (SpiderMonkey `mozjs_sys` 153.8.0-0, Stylo 0.25.0, WebRender 0.70.1). Since 0.9.0 the embedder chooses the TLS crypto provider and the text shaper: `aws-lc-rs` keeps the provider 0.8.0 always used (without one the first HTTPS connection panics), and `harfrust` is Servo's default shaper, a Rust port of HarfBuzz, so the C library HarfBuzz is no longer in the library. Rust stays 1.99.1 and surfman, ipc-channel and gaol keep their versions and patches; the mozjs_sys, servo-fonts-traits, servo-script and servo-net patches apply to the new versions unchanged, and two context lines of the servo-fonts patch were redone. A page's tooltip (an element's `title`) reaches the program as `R5_EV_TOOLTIP`, and BServoView shows it with `BView::SetToolTip()`. `r5_servo_engine_version()` gives the versions of Servo, SpiderMonkey and WebRender, which `engine/build.rs` reads from `Cargo.lock`, so a program does not write them down. Servo 0.9's wheel event carries the keys held (with Shift alone a vertical turn scrolls sideways): `r5_servo_wheel_modifiers()` passes them, and BServoView uses it; `r5_servo_wheel()` stays and sends no keys.

Since 0.8.0-3 Servo is driven by its own wake-ups: `r5_servo_set_waker()` before the first `r5_servo_create()`, then `r5_servo_pump()` and `r5_servo_paint()` on the window thread when woken. Servo allows one instance per process (`servo_config`'s options are a `OnceLock`), and its objects must stay on the thread that built them, so all Servo calls of a process run on one thread (Aomi's `ServoEngine` looper) and every normal window shares that Servo; a private window is its own process. Mouse, wheel and keys go in through `r5_servo_mouse_move()`, `r5_servo_mouse_buttons()`, `r5_servo_wheel()` and `r5_servo_key()`. A normal window passes `AOMI_PROFILE_DIR` (Servo keeps cookies, HSTS and logins there); a private window passes none, so Servo keeps them in memory only.

## Where it lands

`distro/servo/pack-r5servo.py` packs the stripped `libr5servo.so`, `BServoView.h` and `documentation/packages/r5servo/THIRD_PARTY_NOTICES.txt` (every licence, copyright and NOTICE file of the crates and bundled C/C++ code, from `distro/servo/collect-servo-notices.py`) into `r5servo-<version>-x86_64.hpkg` (~49 MiB) in `$SERVO_SRC/r5servo-out`, and prints its sha256. The package is not stored in git. It is a GitHub Release asset of this repository (tag `r5servo-<version>`); `distro/servo/r5servo.sha256` pins the version, the address and the sha256. `scripts/pin-mesa-packages.sh` takes the local build output when its hash matches, otherwise downloads the asset, and stops the build on a wrong hash. It includes the package in `r5-opengl.repo` and pins it, and `distro/UserBuildConfig` adds `r5servo` to `AddHaikuImageSystemPackages`, so jam installs it without running cargo.

A new version: bump `VERSION` in `pack-r5servo.py`, build, pack, put the new hash in `r5servo.sha256`, and upload the package as the asset of a new Release `r5servo-<version>` (that upload needs the owner's go).


- Header: `/boot/system/develop/headers/r5/BServoView.h`
- Library: `/boot/system/lib/libr5servo.so` (soname `libr5servo.so`, symlinked at `/boot/system/develop/lib/libr5servo.so`)
- `scripts/run-r5servo-qemu.sh` supports `R5_SERVO_FROM_PKG=1` to boot a full jam-built image without copying `libr5servo.so` into `non-packaged/`.

`r5-servo-test` links `libr5servo.so`. The guest is started with `GALLIUM_DRIVER=zink`, `LIBGL_ALWAYS_SOFTWARE=1`, `RUST_LOG=net::http_loader=debug`, and `R5_SERVO_PROOF=1`. The GL string that counts is `zink Vulkan 1.4(llvmpipe (LLVM 21.1.8, 256 bits) (MESA_LLVMPIPE))`.

## Measured

26 Nov 2026, Europe/Amsterdam, on this machine, with SpiderMonkey already built. `scripts/build-r5servo.sh`, `-j4`.

| Step | Time |
|---|---|
| `cargo` (incremental, `lib.rs` only) | 16–17 s. An earlier incremental run was 8 s. The first cargo of this crate, still reusing the existing SpiderMonkey artifact, was 577 s. |
| shared link of `libr5servo.so` | 12–15 s |
| link of `r5-servo-test` | under 1 s |
| `target/` | 16G |
| `libr5servo.so` before `strip --strip-unneeded` | 634M |
| `libr5servo.so` after strip | 144M |

A from-scratch SpiderMonkey rebuild was not run for these numbers. Do not start one if `mozjs-sys` is still at `~/r5os/servo-build/mozjs-sys`.

## What already works

26 Nov 2026, QEMU KVM, Zink on Lavapipe. `libr5servo.so` and `r5-servo-test` link. The GL string is `zink Vulkan 1.4(llvmpipe (LLVM 21.1.8, 256 bits) (MESA_LLVMPIPE))`. With the first document as the web view's initial URL, the red `data:` page finishes: `load-finished`, body text `R5`. One read-back pixel was `240 3 0 0`, not `255 0 0 255`. The page is loaded; the alpha byte of that read-back is 0.

## What does not work

The guest never shows an HTTP/2 response.

On the boot of 10:16–10:22 Europe/Amsterdam the guest already had `inet 10.0.2.15` (QEMU user net) and `127.0.0.1`. `net-wait` was 0. It requested `https://http2.pro/api/v1`. `net::http_loader` logged the GET at 10:17 Europe/Amsterdam. At 10:18 the log was `dns error` / `failed to lookup address information: No address associated with hostname`. The page text was `Could not load the requested page: client error (Connect)`. There is no response-version line, so `Protocol()` stays `B_NOT_SUPPORTED`.

From the host, the same minute, `curl` got `HTTP/2 301` to `https://nhacaitop10.win/api/v1`. The name resolves here, and the server speaks HTTP/2. The guest's failure is its own resolver, not "the site is down" and not "Servo has no HTTP/2". That host no longer returns the old `{"http2":1}` body. A 301 page will not match the body check in `Protocol()`, even after DNS works.

Also not done, and not the thing that blocked this boot: the `elf_tls.cpp` change is source only (these boots used `servo.image`), the 5625U stick was not written, and `cargo deny check licenses` was not run.

## What was already tried

1. `LIBRARY_PATH` set to only `non-packaged/lib`. Haiku then does not open `libbe.so`. The variable stays unset. `non-packaged/lib` is already on the default path.
2. Waiting for Deskbar and for `libbe.so`. This image does not sign in by itself, and Deskbar never appeared. The log finished `about:blank` only. The `data:` document did not finish, and HTTP/2 was never requested. One pixel during that boot was already `240 3 0 0`.
3. Creating the engine on `about:blank` and then calling `load()`. The real document was dropped. The first document is now the initial URL.
4. That load from the application thread, without the window lock. The debugger stopped on `Looper must be locked`. `_Start` locks the window before it reads the size.
5. After 3 and 4, about 10:05–10:13 Europe/Amsterdam: the `data:` page finished and the GET was sent. The test had not waited for an address. The page was `client error (Connect)`, with no version line.
6. A boot that waits for a non-loopback address was refused while other sessions had their own QEMU. The guard matched every `qemu-system-x86_64`. It now refuses only a second guest named `r5-servo-proof`. Other guests were not stopped.
7. The 10:16 boot did wait. The address was already there (`10.0.2.15`). Name lookup still failed. An address is not a working resolver.

## Direction

Do not change Servo's HTTP stack for this. The next boot has to make `getaddrinfo("http2.pro")` succeed in the guest, then load the same URL again.

QEMU user net answers DNS at `10.0.2.3`. The next run should print the guest's `resolv.conf` (and the `ifconfig` that this boot only put on the serial log) before the test. If there is no nameserver, or the nameserver does not answer, point the guest at `10.0.2.3` and retry. Do not kill the other QEMU guests. Do not call `scripts/run-qemu-r5.sh`.

The evidence that counts is the `net::http_loader` line that logs the response version. That line is only written after a response. A 301 still counts as HTTP/2 when that line says so. The redirect body is not the proof.

`Protocol()` will stay `B_NOT_SUPPORTED` on that 301, because it only recognises a body that contains `"http2":1` or `HTTP/2`. Servo 0.8 does not give the negotiated version to the embedder except that log. Read the log first. Passing the version into `Protocol()` is a later change in `servo-net`, after a response has been seen.
