# Alpine Vale (Android playtest)

A small action game for Android phones. This is an early playtest, not a store release.

## Download

**[Download the newest version](https://github.com/Rosetta-Legends/alpine-vale/releases/latest/download/AlpineVale.apk)**

This address never changes. Open it again whenever you want the newest version.

## How to install

1. Open the download link on your Android phone.
2. When the download finishes, tap the file to open it.
3. Android will ask whether your browser may install apps. Allow it for this one install.
4. Android may warn that the app is not from the store. That is expected for a playtest.
5. To update later, open the same link and install over the top. You do not need to remove the old one.

## Notes

- Needs a 64-bit Android phone (almost every phone from the last several years).
- The game asks for no permissions and does not need an account.

## Source

The game's source is in this repository: `android-play` (the game, Rust with macroquad), `phone-battle-check` (a check that walks the valley), and `exploration.rs`. Build the library with `cargo build --release --lib --target aarch64-linux-android` in `android-play`.

## Credits

The same text ships inside the app as `assets/CREDITS.txt`.

```
ALPINE VALE - CREDITS

MOTION CAPTURE
The data used in this project was obtained from mocap.cs.cmu.edu.
The database was created with funding from NSF EIA-0196217.

ANIMATION
Universal Animation Library by Quaternius (CC0 1.0).

TEXTURES
Ground, rock and bark textures from Poly Haven (polyhaven.com), CC0 1.0:
stony_dirt_path, rocky_trail, forrest_ground_01, rock_01, marble_cliff_02,
bark_willow_02, pine_bark.

ENGINE
Alpine Vale is written in Rust and uses the Macroquad and Miniquad game
libraries by Fedor Logachev.

THIRD-PARTY SOFTWARE NOTICES
The app contains the open-source software listed here. Each item is used
under the MIT licence, whose text follows the list, unless the line says
otherwise.

  macroquad 0.4.16        @ 2019-2021 Fedor Logachev <not.fl3@gmail.com>
  miniquad 0.4.11         @ 2019-2020 Fedor Logachev <not.fl3@gmail.com>
                          (includes the Android host classes of the app)
  quad-rand 0.2.3         not-fl3 (Fedor Logachev)
  ProggyClean font        Copyright (c) 2004, 2005 Tristan Grimmer
                          (the built-in font inside macroquad)
  image 0.24.9            The image-rs Developers
  png 0.17.16             Copyright (c) 2015 nwin
  jpeg-decoder 0.3.2      Copyright (c) 2016 The jpeg-decoder Developers
  fdeflate 0.3.7          The image-rs Developers
  color_quant 1.1.0       Copyright (c) 2016 PistonDevelopers
  flate2 1.1.11           Copyright (c) 2014-2026 Alex Crichton
  miniz_oxide 0.8.9 and 0.9.1
                          Copyright 2013-2014 RAD Game Tools and Valve Software
                          Copyright 2010-2014 Rich Geldreich and Tenacious
                          Software LLC
                          Copyright (c) 2017 Frommi
                          Copyright (c) 2017-2024 oyvindln
  adler2 2.0.1            Copyright (C) Jonas Schievink
                          <jonasschievink@gmail.com>
  simd-adler32 0.3.10     Copyright (c) 2021 Marvin Countryman
  crc32fast 1.5.6         Copyright (c) 2018 Sam Rijs, Alex Crichton and
                          contributors
  cfg-if 1.0.5            Copyright (c) 2014 Alex Crichton
  bytemuck 1.25.2         Copyright (c) 2019 Daniel "Lokathor" Gee.
  byteorder 1.5.1         Copyright (c) 2015 Andrew Gallant
  bitflags 1.3.2 and 2.13.2
                          Copyright (c) 2014 The Rust Project Developers
  log 0.4.35              Copyright (c) 2014 The Rust Project Developers
  num-traits 0.2.19       Copyright (c) 2014 The Rust Project Developers
  libc 0.2.191            Copyright (c) The Rust Project Developers
  glam 0.27.0             Cameron Hart
  fontdue 0.9.5           Copyright (c) 2019 Joe C (mooman219)
  ttf-parser 0.25.1       Copyright (c) 2018 Yevhenii Reizner
  hashbrown 0.15.5        Copyright (c) 2016 Amanieu d'Antras
  allocator-api2 0.2.22   Zakarum
  equivalent 1.0.3        Copyright (c) 2016--2023 (the equivalent authors)
  core_maths 0.1.1        Copyright (c) 2024 Robert Bastian
  libm 0.2.16             Copyright (c) 2018 Jorge Aparicio
                          Parts come from musl libc,
                          Copyright (c) 2005-2020 Rich Felker, et al.
                          The musl notice for its math code reads:
                          "Much of the math library code (src/math/* and
                          src/complex/*) is
                          Copyright (c) 1993,2004 Sun Microsystems or
                          Copyright (c) 2003-2011 David Schultz or
                          Copyright (c) 2003-2009 Steven G. Kargl or
                          Copyright (c) 2003-2009 Bruce D. Evans or
                          Copyright (c) 2008 Stephen L. Moshier or
                          Copyright (c) 2017-2018 Arm Limited
                          and labelled as such in comments in the individual
                          source files. All have been licensed under extremely
                          permissive terms."
  nanomp3 0.2.0 and nanomp3-core 0.2.0
                          Copyright (c) 2025 Robert B. Langer
  ndk 0.9.0               The Rust Mobile contributors
  ndk-sys 0.2.2 and 0.6.0 The Rust Windowing contributors
  jni-sys 0.3.1 and 0.4.1 Copyright (c) 2015 The rust-jni-sys Developers
  num_enum 0.7.6          Copyright (c) 2018, Daniel Wagner-Hall
  thiserror 1.0.69        David Tolnay
  The Rust standard library
                          The Rust Project contributors
  foldhash 0.1.5          Copyright (c) 2024 Orson Peters (zlib licence)
  zlib-rs 0.6.10          (C) 2024 Trifecta Tech Foundation (zlib licence)

The MIT licence

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
