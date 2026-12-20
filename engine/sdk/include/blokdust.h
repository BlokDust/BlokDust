/* BlokDust engine SDK: a versioned C ABI over the BlokDust engine.
 * SPDX-License-Identifier: AGPL-3.0-or-later */
#ifndef BLOKDUST_H
#define BLOKDUST_H

#include <stddef.h>
#include <stdint.h>

#if defined(__clang__) && defined(__has_attribute)
#if __has_attribute(nonblocking)
#define BD_NONBLOCKING __attribute__((nonblocking))
#endif
#endif
#ifndef BD_NONBLOCKING
#define BD_NONBLOCKING
#endif

#ifdef __cplusplus
extern "C" {
#endif

/* The BlokDust release this library is, as major << 16 | minor << 8 | patch. The same patch and
 * MIDI give bit-identical audio within one version. */
uint32_t bd_version(void);

typedef enum bd_status {
  BD_OK = 0,
  BD_ERROR_ARGUMENT = -1,
  BD_ERROR_PATCH = -2,
  BD_ERROR_MEMORY = -3
} bd_status;

typedef struct bd_instrument bd_instrument;

typedef struct bd_instrument_config {
  /* sizeof(bd_instrument_config) as the caller compiled it. */
  uint32_t struct_size;
  uint32_t sample_rate;
  /* The most frames one process call is given; longer calls are rendered in pieces. */
  uint32_t max_block;
  /* The voices a polyphonic MIDI Input adds to each source it plays; 0 keeps BlokDust's default.
   * Values above the engine's capacity are clamped to it. */
  uint32_t polyphony;
} bd_instrument_config;

/* One MIDI 1.0 channel message. `offset` is its frame within the process call; events are in
 * offset order. System messages are ignored. */
typedef struct bd_midi_event {
  uint32_t offset;
  uint8_t data[3];
  uint8_t size;
} bd_midi_event;

/* Off the audio thread. Returns NULL when the config is invalid or memory runs out. */
bd_instrument* bd_instrument_create(const bd_instrument_config* config);

/* Off the audio thread, even while playing: builds a patch (v2 JSON) to crossfade to. `error`
 * gets why it failed (the old patch plays on), or on success what was dropped, one per line. */
bd_status bd_instrument_load(bd_instrument* instrument, const char* json, size_t json_size,
                             char* error, size_t error_size);

/* Audio thread (one at a time); never allocates, locks or blocks. The patch's top-level MIDI
 * Input blocks hear `events` at their offsets, as in the BlokDust plugin. Silence until loaded. */
void bd_instrument_process(bd_instrument* instrument, const bd_midi_event* events,
                           uint32_t event_count, float* left, float* right,
                           uint32_t frames) BD_NONBLOCKING;

/* Any thread: releases every held note at the start of the next process call. */
void bd_instrument_all_notes_off(bd_instrument* instrument) BD_NONBLOCKING;

/* Off the audio thread, once process has returned for the last time. */
void bd_instrument_destroy(bd_instrument* instrument);

#ifdef __cplusplus
}
#endif

#endif
