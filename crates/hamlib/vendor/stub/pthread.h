/* The two types of winpthreads that Hamlib's headers name, in the sizes of its Windows build. */
#ifndef WSJT_RUST_PTHREAD_STUB_H
#define WSJT_RUST_PTHREAD_STUB_H
#include <stdint.h>
typedef uintptr_t pthread_t;
typedef intptr_t pthread_mutex_t;
#endif
