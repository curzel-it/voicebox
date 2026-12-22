// the C ABI of platforms/ffi/src/lib.rs, written by hand: keep it in step with every vb_* there (tests/discipline.rs checks the names).
#ifndef VOICEBOX_H
#define VOICEBOX_H

#include <stddef.h>
#include <stdint.h>

typedef struct vb_host vb_host;

vb_host *vb_new(void);
void vb_free(vb_host *h);

uint32_t vb_voice(vb_host *h, const uint8_t *name, size_t len);
uint32_t vb_knob(vb_host *h, const uint8_t *key, size_t len, float value);
uint32_t vb_lang(vb_host *h, const uint8_t *code, size_t len);
uint32_t vb_seed(vb_host *h, uint32_t seed);
uint32_t vb_sample_rate(vb_host *h, uint32_t rate);
uint32_t vb_units(vb_host *h, const uint8_t *bytes, size_t len);
uint32_t vb_dictionary(vb_host *h, const uint8_t *bytes, size_t len);

size_t vb_speak(vb_host *h, const uint8_t *text, size_t len);
const float *vb_samples(vb_host *h);
uint32_t vb_sample_rate_of(vb_host *h);
float vb_duration(vb_host *h, const uint8_t *text, size_t len);
const uint8_t *vb_phonemes(vb_host *h, const uint8_t *text, size_t len);
size_t vb_out_len(vb_host *h);

uint8_t *vb_alloc(size_t len);
void vb_free_bytes(uint8_t *ptr, size_t len);

#endif
