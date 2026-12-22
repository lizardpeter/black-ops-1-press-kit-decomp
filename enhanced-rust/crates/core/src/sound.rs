//! Sound cues exactly as the original SWF tags describe them.
//!
//! Positions are 44.1 kHz sample indices and levels are 0..=32768, both as
//! stored in SOUNDINFO. Flash holds the first level before the first point,
//! interpolates linearly between points and holds the last level afterwards.
use crate::Hit;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Point {pub at:u32,pub left:u16,pub right:u16}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Cue {pub sound:u16,pub envelope:&'static [Point]}

const fn p(at:u32,left:u16,right:u16)->Point{Point{at,left,right}}
const FULL:&[Point]=&[p(0,32768,32768)];
const HOVER_A:&[Point]=&[p(0,16264,16504)];
const HOVER_B:&[Point]=&[p(0,16504,16504)];
const HOVER_C:&[Point]=&[p(0,16504,16982)];
const HOVER_D:&[Point]=&[p(0,16504,16264)];
const TRAILER_PRESS:&[Point]=&[p(0,5740,5980)];

/// Root frame 2, StartSound at 878399: the projector reel, faded out at 3.6 s
/// although the embedded MP3 is 68 s long.
pub const REEL:Cue=Cue{sound:52,envelope:&[p(86184,32768,32768),p(158760,0,0)]};
/// Root frame 56, StartSound at 2379915: `gunfight`, faded out after 6.24 s.
pub const MENU_AMBIENCE:Cue=Cue{sound:1,envelope:&[p(0,11002,11242),p(275184,0,0)]};
/// Enhanced only: the original scripts ask an undefined `music` object to loop
/// (bug B0002). The loop plays at the level the original gave this same sound.
pub const MUSIC_LEVEL:f64=11122./32768.;

impl Cue {
    /// Left/right gain at a playback time in seconds.
    pub fn gain(&self,seconds:f64)->(f64,f64){
        let at=seconds.max(0.)*44100.;let e=self.envelope;
        let level=|q:&Point|(f64::from(q.left)/32768.,f64::from(q.right)/32768.);
        let Some(next)=e.iter().position(|q|f64::from(q.at)>at) else{return e.last().map_or((1.,1.),level);};
        if next==0{return level(&e[0]);}
        let (a,b)=(&e[next-1],&e[next]);let t=(at-f64::from(a.at))/f64::from(b.at-a.at);
        let ((al,ar),(bl,br))=(level(a),level(b));(al+(bl-al)*t,ar+(br-ar)*t)
    }
    /// When the envelope ends in silence, the time after which nothing is audible.
    pub fn end(&self)->Option<f64>{
        self.envelope.last().filter(|q|q.left==0&&q.right==0).map(|q|f64::from(q.at)/44100.)
    }
    /// Host-neutral form `id|seconds,left,right;...` for the browser glue.
    pub fn encode(&self)->String{
        let points:Vec<_>=self.envelope.iter().map(|q|format!("{:.6},{:.6},{:.6}",f64::from(q.at)/44100.,f64::from(q.left)/32768.,f64::from(q.right)/32768.)).collect();
        format!("{}|{}",self.sound,points.join(";"))
    }
}

/// DefineButtonSound IdleToOverUp. The launcher and the FLVPlayback component
/// buttons (play/pause, seek) have no sounds in the original.
pub fn hover(hit:Hit)->Option<Cue>{
    let envelope=match hit{
        Hit::Website|Hit::Screens|Hit::Quit|Hit::Wallpaper(_)|Hit::Close|Hit::Previous|Hit::Next=>HOVER_A,
        Hit::Videos|Hit::Thumbnail(_)=>HOVER_B,
        Hit::Wallpapers=>HOVER_C,
        Hit::Trailer(_)=>HOVER_D,
        _=>return None,
    };
    Some(Cue{sound:28,envelope})
}
/// DefineButtonSound OverUpToOverDown.
pub fn press(hit:Hit)->Option<Cue>{
    match hit{
        Hit::Trailer(_)=>Some(Cue{sound:154,envelope:TRAILER_PRESS}),
        _=>hover(hit).map(|_|Cue{sound:2,envelope:FULL}),
    }
}

/// Flash push-button tracking. A press belongs to the button it started on:
/// dragging onto another button neither highlights, sounds nor activates it.
#[derive(Clone,Copy,Debug,Default)]
pub struct Pointer {over:Option<Hit>,captured:Option<Option<Hit>>}
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Input {Move,Down,Up}
#[derive(Clone,Copy,Debug,Default,PartialEq)]
pub struct Response {pub cue:Option<Cue>,pub release:Option<Hit>}
impl Pointer {
    pub fn input(&mut self,hit:Hit,input:Input)->Response{
        let hit=(hit!=Hit::None).then_some(hit);let mut out=Response::default();
        match input{
            Input::Move=>if self.captured.is_none()&&hit!=self.over{self.over=hit;out.cue=hit.and_then(hover);},
            Input::Down=>{
                self.over=hit;self.captured=Some(hit);out.cue=hit.and_then(press);
            }
            Input::Up=>{
                let started=self.captured.take().flatten();
                if hit.is_some()&&started==hit{out.release=hit;}
                // Releasing over a different button enters it: idle -> over.
                else if hit!=self.over{out.cue=hit.and_then(hover);}
                self.over=hit;
            }
        }
        out
    }
    /// The button to draw as hovered, and whether it is held down.
    pub fn visual(&self,hit:Hit)->(Hit,bool){
        match self.captured{None=>(hit,false),Some(c) if c==Some(hit)=>(hit,true),Some(_)=>(Hit::None,false)}
    }
    pub fn cancel(&mut self){*self=Self::default();}
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn reel_fades_to_silence_as_authored(){
        assert_eq!(REEL.gain(0.),(1.,1.));assert_eq!(REEL.gain(1.9),(1.,1.));
        let mid=REEL.gain((86184.+158760.)/2./44100.);assert!((mid.0-0.5).abs()<1e-6);
        assert_eq!(REEL.gain(10.),(0.,0.));assert!((REEL.end().unwrap()-3.6).abs()<1e-9);
        assert_eq!(MENU_AMBIENCE.end(),Some(6.24));assert_eq!(press(Hit::Quit).unwrap().end(),None);
    }
    #[test]fn encoded_cue_is_in_seconds_and_gain(){
        assert_eq!(press(Hit::Trailer(1)).unwrap().encode(),"154|0.000000,0.175171,0.182495");
        assert_eq!(REEL.encode(),"52|1.954286,1.000000,1.000000;3.600000,0.000000,0.000000");
    }
    #[test]fn only_authored_buttons_make_noise(){
        for h in [Hit::None,Hit::Accept,Hit::Decline,Hit::PlayPause,Hit::Seek]{assert!(hover(h).is_none()&&press(h).is_none());}
        for h in [Hit::Wallpapers,Hit::Videos,Hit::Screens,Hit::Website,Hit::Quit,Hit::Wallpaper(1),Hit::Thumbnail(9),Hit::Close,Hit::Previous,Hit::Next]{
            assert_eq!(hover(h).unwrap().sound,28);assert_eq!(press(h).unwrap().sound,2);
        }
    }
    #[test]fn pointer_tracks_like_a_flash_button(){
        let mut p=Pointer::default();
        assert_eq!(p.input(Hit::Videos,Input::Move).cue.unwrap().sound,28);
        assert_eq!(p.input(Hit::Videos,Input::Move),Response::default());
        assert_eq!(p.input(Hit::Videos,Input::Down).cue.unwrap().sound,2);
        assert_eq!(p.visual(Hit::Videos),(Hit::Videos,true));
        // Drag off, onto a neighbour, and release there: no activation.
        assert_eq!(p.input(Hit::Screens,Input::Move),Response::default());
        assert_eq!(p.visual(Hit::Screens),(Hit::None,false));
        let r=p.input(Hit::Screens,Input::Up);assert_eq!(r.release,None);assert_eq!(r.cue.unwrap().sound,28);
        // A press on empty space released over a button does nothing either.
        p.input(Hit::None,Input::Down);assert_eq!(p.input(Hit::Quit,Input::Up).release,None);
        p.input(Hit::Quit,Input::Down);assert_eq!(p.input(Hit::Quit,Input::Up).release,Some(Hit::Quit));
    }
}
