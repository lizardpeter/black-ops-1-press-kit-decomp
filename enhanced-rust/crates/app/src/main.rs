mod media;
use media::Media;
use presskit_core::{App,Cursor,Effect,Hit,Input,Scene,Stage};
use presskit_renderer::{Renderer,Layer};
use presskit_renderer::background::{BackgroundArt,BackgroundTimeline};
use presskit_renderer::foreground::{ForegroundArt,ForegroundTimeline};
use presskit_renderer::control_pack::{ControlPack,ControlCache,ControlVisual};
use std::{sync::Arc,path::PathBuf,time::Instant};
use winit::{application::ApplicationHandler,event::{WindowEvent,ElementState,MouseButton},event_loop::{ActiveEventLoop,EventLoop},window::{Window,WindowId}};
const VERTEX:&str=include_str!("../../../shaders/generated/vertex.wgsl");
const FRAGMENT:&str=include_str!("../../../shaders/generated/fragment.wgsl");
struct Gpu{
    window:Arc<Window>,surface:wgpu::Surface<'static>,device:wgpu::Device,queue:wgpu::Queue,config:wgpu::SurfaceConfiguration,renderer:Renderer,
    art:Option<Layer>,background:Option<BackgroundArt>,foreground:Option<ForegroundArt>,last_art:String,video:Option<Layer>,last_video:u64,chrome:Option<Layer>,chrome_kind:Scene,pack:Option<ControlPack>,launcher:Vec<Layer>,native_launcher:Option<presskit_renderer::launcher::LauncherArt>,controls:ControlCache,_instance:wgpu::Instance
}
impl Gpu{
    async fn new(window:Arc<Window>)->Self{
        let instance=wgpu::Instance::default();let surface=instance.create_surface(window.clone()).expect("surface");
        let adapter=instance.request_adapter(&wgpu::RequestAdapterOptions{compatible_surface:Some(&surface),..Default::default()}).await.expect("GPU adapter");
        let mut descriptor=wgpu::DeviceDescriptor::default();descriptor.required_limits.max_texture_dimension_2d=adapter.limits().max_texture_dimension_2d;
        let (device,queue)=adapter.request_device(&descriptor,None).await.expect("GPU device");
        let size=window.inner_size();let mut config=surface.get_default_config(&adapter,size.width.max(1),size.height.max(1)).expect("surface config");
        let caps=surface.get_capabilities(&adapter);
        if let Some(f)=caps.formats.iter().find(|f|f.is_srgb()){config.format=*f;}
        surface.configure(&device,&config);
        let renderer=Renderer::new(&device,&queue,config.format,VERTEX,FRAGMENT,"vertexMain","fragmentMain");
        Self{window,surface,device,queue,config,renderer,art:None,background:None,foreground:None,last_art:String::new(),video:None,last_video:0,chrome:None,chrome_kind:Scene::Launcher,pack:None,launcher:vec![],native_launcher:None,controls:ControlCache::default(),_instance:instance}
    }
    fn resize(&mut self,w:u32,h:u32){if w>0&&h>0{let(w,h)=presskit_core::layout::fit_surface(w,h,self.device.limits().max_texture_dimension_2d);if (w,h)!=(self.config.width,self.config.height){self.config.width=w;self.config.height=h;self.surface.configure(&self.device,&self.config);}}}
    fn image(&self,path:&std::path::Path,rect:[f32;4])->Option<Layer>{
        let img=image::open(path).map_err(|e|eprintln!("{}: {e}",path.display())).ok()?.into_rgba8();
        Some(self.renderer.layer(&self.device,&self.queue,img.as_raw(),img.width(),img.height(),rect))
    }
    fn draw(&mut self,root:&std::path::Path,app:&App,photo:&Option<String>,media:&Media,states:[u8;4],hit:Hit,pressed:bool){
        let layered=(self.foreground.is_some()||root.join("art/foreground/75.png").is_file())&&self.background.as_ref().is_some_and(|b|b.ready());
        let fg_on=layered&&self.foreground.is_some()&&matches!(app.scene(),Scene::Transition|Scene::Welcome|Scene::Wallpapers|Scene::Videos|Scene::Screens);
        let (path,rect)=match app.scene(){
            Scene::Launcher=>(if self.native_launcher.is_some(){String::new()}else{"art/launcher/1.png".to_string()},[390.,210.,500.,300.]),
            Scene::Gallery=>(photo.clone().unwrap_or_default(),[0.,0.,1280.,720.]),
            Scene::Intro|Scene::Video=>(String::new(),[0.,0.,1280.,720.]),
            _ if fg_on=>(String::new(),[0.,0.,1280.,720.]),
            _=>(format!("art/{}/{}.png",if layered{"foreground"}else{"presskit"},app.frame),[0.,0.,1280.,720.])
        };
        if path!=self.last_art{self.art=if path.is_empty(){None}else{self.image(&root.join(&path),rect)};self.last_art=path;}
        let bg_on=layered&&app.frame>=56&&!matches!(app.scene(),Scene::Gallery|Scene::Video);
        if bg_on{if let Some(bg)=&mut self.background{bg.update(&self.renderer,&self.device,&self.queue,app.background.frame);}}
        if fg_on{self.foreground.as_mut().unwrap().update(&self.renderer,&self.queue,app.frame);}
        if fg_on{let selected=match hit{Hit::Trailer(id)|Hit::Thumbnail(id)|Hit::Wallpaper(id)=>id,Hit::Quit=>255,Hit::Website=>240,Hit::Screens=>241,Hit::Videos=>242,Hit::Wallpapers=>243,_=>0};self.foreground.as_mut().unwrap().update_menu(&self.renderer,&self.device,&self.queue,selected,pressed);}
        let media_on=matches!(app.scene(),Scene::Video|Scene::Intro);
        if media_on&&self.last_video!=media.revision{self.last_video=media.revision;if let Some(p)=&media.frame{
            if let Some(v)=&self.video{self.queue.write_texture(wgpu::TexelCopyTextureInfo{texture:&v.texture,mip_level:0,origin:wgpu::Origin3d::ZERO,aspect:wgpu::TextureAspect::All},p,wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(media::WIDTH*4),rows_per_image:Some(media::HEIGHT)},wgpu::Extent3d{width:media::WIDTH,height:media::HEIGHT,depth_or_array_layers:1});}else{self.video=Some(self.renderer.layer(&self.device,&self.queue,p,media::WIDTH,media::HEIGHT,[0.,0.,1280.,720.]));}
        }else{self.video=None;}}
        if self.pack.is_none()&&matches!(app.scene(),Scene::Video|Scene::Gallery){if self.chrome_kind!=app.scene(){self.chrome=self.image(&root.join(if app.scene()==Scene::Video{"art/video_controls/1.png"}else{"art/gallery_controls/1.png"}),[200.,app.controls.y as f32,880.,90.]);self.chrome_kind=app.scene();}if let Some(c)=&mut self.chrome{self.renderer.reposition(&self.device,c,[200.,app.controls.y as f32,880.,90.]);}}else{self.chrome=None;self.chrome_kind=Scene::Launcher;}
        if matches!(app.scene(),Scene::Video|Scene::Gallery){
            let gallery=app.scene()==Scene::Gallery;let text=if gallery{app.gallery.counter()}else{format!("{}/{}",presskit_core::flash_time(media.position()),presskit_core::flash_time(media.duration()))};
            self.controls.update(self.pack.as_ref(),&self.renderer,&self.device,&self.queue,ControlVisual{y:app.controls.y as f32,gallery,paused:media.paused,progress:if media.duration()>0.{(media.position()/media.duration())as f32}else{0.},text,states});
        }else{self.controls.clear();}
        if app.scene()==Scene::Launcher{if let Some(a)=&mut self.native_launcher{a.update(&self.renderer,&self.queue,match hit{Hit::Accept=>1,Hit::Decline=>2,_=>0},pressed);}}
        let size=self.window.inner_size();if size.width==0||size.height==0{return;}
        let frame=match self.surface.get_current_texture(){Ok(f)=>f,Err(wgpu::SurfaceError::Lost|wgpu::SurfaceError::Outdated)=>{self.resize(size.width,size.height);return;},Err(e)=>{eprintln!("surface: {e}");return;}};
        let view=frame.texture.create_view(&Default::default());
        let mut encoder=self.device.create_command_encoder(&Default::default());
        let stage=Stage::fit(f64::from(size.width),f64::from(size.height));
        let mut layers=vec![];let mut filters=vec![];if bg_on{if let Some(b)=&self.background{layers.extend(b.layers(app.background.frame));}}if fg_on{let(fg,spans)=self.foreground.as_ref().unwrap().layers_and_filters();let offset=layers.len();filters.extend(spans.into_iter().map(|mut s|{s.start+=offset;s.end+=offset;s}));layers.extend(fg);}if let Some(a)=&self.art{layers.push(a);}if app.scene()==Scene::Launcher{if let Some(a)=&self.native_launcher{layers.extend(a.layers());}else if self.art.is_some(){layers.extend(self.launcher.iter());}}if media_on{if let Some(v)=&self.video{layers.push(v);}}if let Some(c)=&self.chrome{layers.push(c);}layers.extend(self.controls.layers().iter());
        self.renderer.render_filtered(&mut encoder,&view,&layers,&filters,[stage.x as f32,stage.y as f32,(1280.*stage.scale) as f32,(720.*stage.scale) as f32]);
        self.queue.submit([encoder.finish()]);frame.present();
    }
}
struct Host{root:PathBuf,app:App,gpu:Option<Gpu>,pointer:Option<(f64,f64)>,last:Instant,photo:Option<String>,media:Media,cursor:Option<Cursor>}
/// Hand a file or web page to the operating system, like the original getURL.
fn open_external(target:&std::ffi::OsStr)->std::io::Result<()>{
    let program=if cfg!(windows){"explorer"}else if cfg!(target_os="macos"){"open"}else{"xdg-open"};
    let mut child=std::process::Command::new(program).arg(target).spawn()?;
    std::thread::spawn(move||{let _=child.wait();});Ok(())
}
impl Host{
    fn point(&self)->Option<(f64,f64)>{
        let s=self.gpu.as_ref()?.window.inner_size();let (x,y)=self.pointer?;
        Stage::fit(s.width.into(),s.height.into()).point(x,y)
    }
    fn dispatch(&mut self,event_loop:&ActiveEventLoop){
        for effect in self.app.effects(){match effect{
            Effect::Quit=>event_loop.exit(),
            Effect::Fullscreen=>if let Some(g)=&self.gpu{g.window.set_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));},
            Effect::Image(p)=>self.photo=Some(p),
            Effect::ReadXml(_)=>{
                // Temporary manifest reader for the known original XML structure.
                if let Ok(xml)=std::fs::read_to_string(self.root.join(presskit_core::SCREEN_XML)){
                    let paths=xml.split("<image>").skip(1).filter_map(|s|s.split_once("</image>").map(|x|x.0.to_owned())).filter(|s|s.starts_with("payload/screens/")&&!s.contains("..")).collect();
                    self.app.xml_loaded(paths);
                }
            }
            Effect::Play(p)=>if let Err(e)=self.media.play(&self.root.join(p)){eprintln!("Media {p}: {e}");if let Some(g)=&self.gpu{g.window.set_title(&format!("Media error: {e} — Enter to skip"));}},
            Effect::StopVideo=>self.media.stop(),
            Effect::ToggleVideo=>{if let Err(e)=self.media.toggle(){eprintln!("pause: {e}");}},
            Effect::Seek(v)=>{if let Err(e)=self.media.seek(v){eprintln!("seek: {e}");}},
            Effect::Music(on)=>self.media.music(&self.root.join("art/sounds/1.mp3"),on),
            Effect::Sound(cue)=>self.media.sound(&self.root.join(format!("art/sounds/{}.mp3",cue.sound)),&cue),
            Effect::Open(target)=>{
                let result=if target.starts_with("http"){open_external(target.as_ref())}
                    // Build the path from components: Explorer needs native separators.
                    else{open_external(target.split('/').fold(self.root.clone(),|p,s|p.join(s)).as_os_str())};
                if let Err(e)=result{eprintln!("open {target}: {e}");}
            }
        }}
    }
}
impl ApplicationHandler for Host{
    fn resumed(&mut self,ev:&ActiveEventLoop){
        if self.gpu.is_none(){
            let w=Arc::new(ev.create_window(Window::default_attributes().with_title("Black Ops Press Kit — Rust development").with_inner_size(winit::dpi::LogicalSize::new(1280.,720.))).expect("window"));
            let mut gpu=pollster::block_on(Gpu::new(w));if let Ok(bytes)=std::fs::read(self.root.join("art/vector/launcher.pkv")){if bytes.starts_with(b"PKL2"){gpu.native_launcher=presskit_renderer::launcher::LauncherArt::read(&bytes,&gpu.renderer,&gpu.device,&gpu.queue).ok();}else if let Ok(p)=ControlPack::read_launcher(&bytes){gpu.launcher=p.launcher_layers(&gpu.renderer,&gpu.device,&gpu.queue);}}gpu.pack=std::fs::read(self.root.join("art/vector/controls.pkv")).ok().and_then(|b|ControlPack::read(&b).ok());if let Ok(bytes)=std::fs::read(self.root.join("art/background-source/timeline.pbg")){if let Ok(t)=BackgroundTimeline::read(&bytes){let mut bg=BackgroundArt::new(t);for i in 0..4{if let Some(l)=gpu.image(&self.root.join(format!("art/background-source/{i}.jpg")),[0.,0.,1280.,720.]){let _=bg.install(i,l);}}if bg.ready(){gpu.background=Some(bg);}}}if let Ok(bytes)=std::fs::read(self.root.join("art/foreground-source/timeline.pfg")){if let Ok(t)=ForegroundTimeline::read(&bytes){let mut fg=ForegroundArt::new(t);if fg.needs_menu(){if let Ok(b)=std::fs::read(self.root.join("art/foreground-source/menu.pkm")){let _=fg.install_menu(&b);}}for i in fg.missing(){if let Some(l)=gpu.image(&self.root.join(format!("art/foreground-source/{}",fg.filename(i))),[0.,0.,1.,1.]){let _=fg.install(i,l);}}if fg.missing().is_empty()&&!fg.needs_menu(){gpu.foreground=Some(fg);}}}self.gpu=Some(gpu);self.last=Instant::now();
        }
    }
    fn window_event(&mut self,ev:&ActiveEventLoop,_:WindowId,event:WindowEvent){
        match event{
            WindowEvent::CloseRequested=>ev.exit(),
            WindowEvent::Resized(s)=>if let Some(g)=&mut self.gpu{g.resize(s.width,s.height);},
            WindowEvent::CursorMoved{position,..}=>{self.pointer=Some((position.x,position.y));self.app.controls.activity();let p=self.point();self.app.pointer(p,Input::Move);}
            WindowEvent::CursorLeft{..}=>{self.pointer=None;self.app.pointer(None,Input::Move);}
            WindowEvent::MouseInput{state:ElementState::Pressed,button:MouseButton::Left,..}=>{self.app.controls.activity();let p=self.point();self.app.pointer(p,Input::Down);}
            WindowEvent::MouseInput{state:ElementState::Released,button:MouseButton::Left,..}=>{
                let p=self.point();if let Some(h)=self.app.pointer(p,Input::Up){self.app.activate(h,p.map_or(0.,|p|p.0));}
            }
            WindowEvent::KeyboardInput{event,..} if event.state==ElementState::Pressed=>{
                use winit::keyboard::{Key,NamedKey};
                match event.logical_key{
                    Key::Named(NamedKey::Enter)=>if self.app.scene()==Scene::Launcher{self.app.activate(Hit::Accept,0.);}else{self.media.stop();self.app.media_complete();},
                    Key::Named(NamedKey::Escape)=>if matches!(self.app.scene(),Scene::Gallery|Scene::Video){self.app.activate(Hit::Close,0.);}else{ev.exit();},
                    Key::Named(NamedKey::Space)=>self.app.activate(Hit::PlayPause,0.),
                    Key::Named(NamedKey::ArrowLeft)=>self.app.activate(Hit::Previous,0.),
                    Key::Named(NamedKey::ArrowRight)=>self.app.activate(Hit::Next,0.),
                    _=>{}
                }
            }
            WindowEvent::RedrawRequested=>{
                let now=Instant::now();self.app.advance((now-self.last).as_secs_f64()*1000.);self.last=now;if self.media.update(){self.app.media_complete();self.media.stop();}self.dispatch(ev);
                let point=self.point();let (hit,pressed)=self.app.visual(point);let cursor=self.app.cursor(point);
                if let Some(g)=&mut self.gpu{
                    if self.cursor!=Some(cursor){self.cursor=Some(cursor);g.window.set_cursor_visible(cursor!=Cursor::Hidden);g.window.set_cursor(if cursor==Cursor::Hand{winit::window::CursorIcon::Pointer}else{winit::window::CursorIcon::Default});}
                    g.draw(&self.root,&self.app,&self.photo,&self.media,presskit_core::control_states(hit,pressed),hit,pressed);
                }
            }
            _=>{}
        }
        self.dispatch(ev);
    }
    fn about_to_wait(&mut self,_:&ActiveEventLoop){if let Some(g)=&self.gpu{g.window.request_redraw();}}
}
fn main(){
    let root=std::env::args_os().nth(1).map(PathBuf::from).expect("usage: presskit-app <prepared assets>");
    let event_loop=EventLoop::new().expect("event loop");
    let mut host=Host{root,app:App::default(),gpu:None,pointer:None,last:Instant::now(),photo:None,media:Media::default(),cursor:None};event_loop.run_app(&mut host).expect("run");
}
