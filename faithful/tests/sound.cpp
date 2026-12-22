#include "presskit/sound.hpp"
#include <cmath>
#include <cstdlib>
using namespace presskit;
static void check(bool b){if(!b)std::abort();}
static bool near(double a,double b){return std::abs(a-b)<1e-6;}
int main(){
    check(near(cue_level(reel_cue,0).left,1)&&near(cue_level(reel_cue,1.9).right,1));
    check(near(cue_level(reel_cue,(86184+158760)/2/44100.0).left,0.5));
    check(near(cue_level(reel_cue,60).left,0)&&near(*cue_end(reel_cue),3.6)&&near(*cue_end(ambience_cue),6.24));
    check(near(cue_level(ambience_cue,0).left,11002/32768.0));
    for(auto k:{HitKind::none,HitKind::accept,HitKind::decline,HitKind::play_pause,HitKind::seek})check(!hover_cue({k})&&!press_cue({k}));
    for(auto k:{HitKind::wallpaper_menu,HitKind::videos_menu,HitKind::screens_menu,HitKind::website,HitKind::quit,HitKind::wallpaper,HitKind::thumbnail,HitKind::close_media,HitKind::previous,HitKind::next})
        check(hover_cue({k})->sound==28&&press_cue({k})->sound==2&&!cue_end(*press_cue({k})));
    check(press_cue({HitKind::trailer,1})->sound==154&&near(cue_level(*press_cue({HitKind::trailer,1}),5).left,5740/32768.0));
}
