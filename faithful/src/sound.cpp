#include "presskit/sound.hpp"
namespace presskit {
// StartSound at 878399 (frame 2) and 2379915 (frame 56, exported "gunfight").
const Cue reel_cue{52,{{86184,32768,32768},{158760,0,0}},2};
const Cue ambience_cue{1,{{0,11002,11242},{275184,0,0}},2};
Level cue_level(const Cue& c,double seconds){
    if(!c.count)return {1,1};
    const double at=seconds*44100;const auto &a=c.points[0],&b=c.points[c.count-1];
    double t=at<=a.at||c.count==1?0:at>=b.at?1:(at-a.at)/(double(b.at)-a.at);
    return {(a.left+(b.left-a.left)*t)/32768,(a.right+(b.right-a.right)*t)/32768};
}
std::optional<double> cue_end(const Cue& c){
    if(!c.count)return std::nullopt;
    const auto& last=c.points[c.count-1];
    if(last.left||last.right)return std::nullopt;
    return last.at/44100.0;
}
// DefineButtonSound, IdleToOverUp, sound 28. Buttons 29, 36, 39, 42, 115, 118,
// 155, 189, 219, 231 and 238; launcher and component buttons have none.
std::optional<Cue> hover_cue(Hit h){
    int l=16264,r=16504;
    switch(h.kind){
    case HitKind::website:case HitKind::screens_menu:case HitKind::quit:case HitKind::wallpaper:
    case HitKind::close_media:case HitKind::previous:case HitKind::next:break;
    case HitKind::videos_menu:case HitKind::thumbnail:l=16504;break;
    case HitKind::wallpaper_menu:l=16504;r=16982;break;
    case HitKind::trailer:l=16504;r=16264;break;
    default:return std::nullopt;
    }
    return Cue{28,{{0,l,r}},1};
}
// OverUpToOverDown: sound 2 at full level, trailers sound 154 at about 18%.
std::optional<Cue> press_cue(Hit h){
    if(h.kind==HitKind::trailer)return Cue{154,{{0,5740,5980}},1};
    if(!hover_cue(h))return std::nullopt;
    return Cue{2,{},0};
}
}
