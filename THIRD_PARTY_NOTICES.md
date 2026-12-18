# Chromium CSS property metadata

The inherited longhand names in `cli/src/css/inherited.txt` were extracted from
[Chromium's CSS property metadata](https://github.com/chromium/chromium/blob/main/third_party/blink/renderer/core/css/css_properties.json5)
on 2026-12-18. Entries marked inherited were sorted, excluding internal properties.

Copyright 2017 The Chromium Authors

Copyright 2015 The Chromium Authors

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

   * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
   * Neither the name of Google LLC nor the names of its
contributors may be used to endorse or promote products derived from
this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

# Impeccable

Copyright 2025 Paul Bakaus. Licensed under [Apache 2.0](LICENSES/impeccable.txt).

The shadow parser in core/src/shadow.rs adapts split_shadow_layers,
parse_shadow_layers and box_shadow_paints, including computed test examples, from
[Impeccable engine-v0.1.54](https://github.com/pbakaus/impeccable/blob/08fbb290572705f31dd1f7f78eeeffedc21b619a/crates/foundation/src/css/measures.rs).
Diometra uses a depth counter, reads computed px tokens, retains the original
color and reports skipped, transparent and zero-extent layers separately.
