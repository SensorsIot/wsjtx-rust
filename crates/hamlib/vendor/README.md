# Hamlib 4.7.2 for Windows x64

The files of the official release `hamlib-w64-4.7.2.zip` (https://github.com/Hamlib/Hamlib/releases)
that the build needs, unchanged: the library with the three libraries it loads, the headers `rig.h`
includes, and the licences. The library is under the LGPL 2.1 or later (`LICENSE.txt`,
`COPYING.LIB.txt`); its source is at the same address.

`build.rs` puts the four DLLs beside every executable that links this crate. An installed product
needs them beside its executable too.

`stub/pthread.h` is not part of Hamlib: MSVC has no `pthread.h`, and Hamlib's headers need two of
its types.
