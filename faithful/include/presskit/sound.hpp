#pragma once
#include "presskit/hit_test.hpp"
#include <optional>
namespace presskit {
// SOUNDINFO as stored in the original tags: positions in 44.1 kHz samples,
// levels 0..32768. Levels hold before the first and after the last point.
struct EnvelopePoint { unsigned at; int left,right; };
struct Cue { int sound=0; EnvelopePoint points[2]{}; int count=0; };
struct Level { double left,right; };
extern const Cue reel_cue;      // root frame 2
extern const Cue ambience_cue;  // root frame 56
Level cue_level(const Cue& cue,double seconds);
// Playback time after which a fading cue is silent.
std::optional<double> cue_end(const Cue& cue);
std::optional<Cue> hover_cue(Hit hit);
std::optional<Cue> press_cue(Hit hit);
}
