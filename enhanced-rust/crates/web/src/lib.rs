#![cfg(target_arch="wasm32")]
use presskit_core::{App,Cursor,Effect,Hit,Input,Scene,Stage,flash_time};
use presskit_renderer::{Layer,Renderer};
use presskit_renderer::background::{BackgroundArt,BackgroundTimeline};
use presskit_renderer::foreground::{ForegroundArt,ForegroundTimeline};
use presskit_renderer::control_pack::{ControlPack,ControlCache,ControlVisual};
use presskit_core::assets::AssetPlan;
use wasm_bindgen::prelude::*;
use web_sys::{HtmlCanvasElement,HtmlVideoElement,ImageBitmap};
use js_sys::Array;
use std::collections::HashMap;
const VS:&str=include_str!("../../../shaders/generated/vertex.wgsl");
const FS:&str=include_str!("../../../shaders/generated/fragment.wgsl");
fn error(e:impl std::fmt::Debug)->JsValue{JsValue::from_str(&format!("{e:?}"))}
fn pair(kind:&str,value:&str)->Array{Array::of2(&kind.into(),&value.into())}

// Read back exactly the submitted texture, with no browser/compositor dependency.
// The surface capture is opt-in; the normal frame path never maps GPU buffers.
struct Capture{buffer:wgpu::Buffer,w:u32,h:u32,row:u32,bgra:bool}
impl Capture{
    fn encode(device:&wgpu::Device,e:&mut wgpu::CommandEncoder,t:&wgpu::Texture)->Self{
        let(w,h)=(t.width(),t.height());let row=(w*4).div_ceil(256)*256;
        let buffer=device.create_buffer(&wgpu::BufferDescriptor{label:Some("diagnostic pixel readback"),size:u64::from(row)*u64::from(h),usage:wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::MAP_READ,mapped_at_creation:false});
        e.copy_texture_to_buffer(wgpu::TexelCopyTextureInfo{texture:t,mip_level:0,origin:wgpu::Origin3d::ZERO,aspect:wgpu::TextureAspect::All},wgpu::TexelCopyBufferInfo{buffer:&buffer,layout:wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(row),rows_per_image:Some(h)}},wgpu::Extent3d{width:w,height:h,depth_or_array_layers:1});
        Self{buffer,w,h,row,bgra:matches!(t.format(),wgpu::TextureFormat::Bgra8Unorm|wgpu::TextureFormat::Bgra8UnormSrgb)}
    }
    fn promise(self)->js_sys::Promise{
        let Self{buffer,w,h,row,bgra}=self;
        js_sys::Promise::new(&mut |resolve,reject|{
            let readback=buffer.clone();
            buffer.slice(..).map_async(wgpu::MapMode::Read,move |result|{
                if let Err(e)=result{let _=reject.call1(&JsValue::UNDEFINED,&error(e));return;}
                let bytes=readback.slice(..).get_mapped_range();
                let mut rgba=Vec::with_capacity((w*h*4)as usize);
                for line in bytes.chunks_exact(row as usize){rgba.extend_from_slice(&line[..w as usize*4]);}
                drop(bytes);readback.unmap();
                if bgra{for p in rgba.chunks_exact_mut(4){p.swap(0,2);}}
                let array=js_sys::Uint8Array::from(rgba.as_slice());
                let value=Array::of3(&JsValue::from(w),&JsValue::from(h),&array.into());
                let _=resolve.call1(&JsValue::UNDEFINED,&value.into());
            });
        })
    }
}
#[wasm_bindgen]
pub struct WebPlayer{
    app:App,canvas:HtmlCanvasElement,surface:wgpu::Surface<'static>,device:wgpu::Device,queue:wgpu::Queue,
    config:wgpu::SurfaceConfiguration,renderer:Renderer,images:HashMap<String,(Layer,u64)>,video:Option<Layer>,
    photo:String,layered:bool,serial:u64,control_y:f32,video_stamp:f64,last_foreground:Option<String>,background:Option<BackgroundArt>,foreground:Option<ForegroundArt>,pack:Option<ControlPack>,launcher:Vec<Layer>,native_launcher:Option<presskit_renderer::launcher::LauncherArt>,controls:ControlCache,mouse:Option<(f64,f64)>,pending_menu:Option<Hit>,
    // Keep the owning WebGPU context alive until all surface/device resources drop.
    capture_requested:bool,surface_capture:Option<Capture>,
    _instance:wgpu::Instance,
}
#[wasm_bindgen]
impl WebPlayer{
    pub async fn create(canvas:HtmlCanvasElement,layered:bool)->Result<WebPlayer,JsValue>{
        let instance=wgpu::Instance::new(&wgpu::InstanceDescriptor{backends:wgpu::Backends::BROWSER_WEBGPU,..Default::default()});
        let surface=instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone())).map_err(error)?;
        let adapter=instance.request_adapter(&wgpu::RequestAdapterOptions{compatible_surface:Some(&surface),..Default::default()}).await.ok_or_else(||JsValue::from_str("WebGPU adapter unavailable"))?;
        let mut descriptor=wgpu::DeviceDescriptor::default();descriptor.required_limits.max_texture_dimension_2d=adapter.limits().max_texture_dimension_2d;
        let (device,queue)=adapter.request_device(&descriptor,None).await.map_err(error)?;
        let mut config=surface.get_default_config(&adapter,canvas.width().max(1),canvas.height().max(1)).ok_or_else(||JsValue::from_str("surface configuration unavailable"))?;
        // Browser canvases expect their advertised native format (normally
        // Bgra8Unorm) with sRGB-encoded channels. The resolved stage already
        // contains those channels, so do not reinterpret the canvas as an
        // sRGB texture view. The desktop host can still use sRGB attachments.
        config.view_formats.clear();
        if surface.get_capabilities(&adapter).usages.contains(wgpu::TextureUsages::COPY_SRC){config.usage|=wgpu::TextureUsages::COPY_SRC;}
        if surface.get_capabilities(&adapter).alpha_modes.contains(&wgpu::CompositeAlphaMode::Opaque){
            config.alpha_mode=wgpu::CompositeAlphaMode::Opaque;
        }
        let (w,h)=presskit_core::layout::fit_surface(config.width,config.height,device.limits().max_texture_dimension_2d);
        config.width=w;config.height=h;
        canvas.set_width(w);canvas.set_height(h);
        surface.configure(&device,&config);
        let renderer=Renderer::new(&device,&queue,config.format,VS,FS,"vertexMain","fragmentMain");
        Ok(Self{app:App::default(),canvas,surface,device,queue,config,renderer,images:HashMap::new(),video:None,photo:String::new(),layered,serial:0,control_y:-1.,video_stamp:-1.,last_foreground:None,background:None,foreground:None,pack:None,launcher:vec![],native_launcher:None,controls:ControlCache::default(),mouse:None,pending_menu:None,capture_requested:false,surface_capture:None,_instance:instance})
    }
    pub fn resize(&mut self,w:u32,h:u32){let (w,h)=presskit_core::layout::fit_surface(w,h,self.device.limits().max_texture_dimension_2d);if (w,h)!=(self.config.width,self.config.height){self.canvas.set_width(w);self.canvas.set_height(h);self.config.width=w;self.config.height=h;self.surface.configure(&self.device,&self.config);}}
    pub fn advance(&mut self,ms:f64){
        if let Some(hit)=self.pending_menu{
            if let Some(target)=self.app.steady_menu_frame(hit){
                if self.menu_target_missing(target).is_empty(){
                    self.pending_menu=None;
                    self.app.activate_steady_menu(hit);
                }
            }else{self.pending_menu=None;}
        }
        let foreground_ready=self.foreground.as_ref().is_none_or(|fg|fg.ready_frame(self.app.frame));
        let background_ready=!self.layered||self.app.frame<56||self.background.as_ref().is_some_and(|bg|bg.ready_frame(self.app.background.frame));
        self.app.advance_when_ready(ms,foreground_ready&&background_ready);
    }
    pub fn scene(&self)->String{format!("{:?}",self.app.scene())}
    pub fn frame(&self)->u16{self.app.frame}
    pub fn controls_y(&self)->f64{self.app.controls.y}
    pub fn gallery_counter(&self)->String{self.app.gallery.counter()}
    pub fn media_time(&self,position:f64,duration:f64)->String{format!("{}/{}",flash_time(position),flash_time(duration))}
    fn track(&mut self,x:f64,y:f64,input:Input)->Option<Hit>{
        self.app.controls.activity();
        self.mouse=Stage::fit(self.config.width.into(),self.config.height.into()).point(x,y);
        self.app.pointer(self.mouse,input)
    }
    pub fn pointer_move(&mut self,x:f64,y:f64){self.track(x,y,Input::Move);}
    pub fn pointer_down(&mut self,x:f64,y:f64){self.track(x,y,Input::Down);}
    pub fn pointer_up(&mut self,x:f64,y:f64){
        let Some(h)=self.track(x,y,Input::Up) else{return;};
        if !self.input_ready(){return;}
        if self.app.steady_menu_frame(h).is_some(){self.pending_menu=Some(h);}
        else{self.pending_menu=None;self.app.activate(h,self.mouse.map_or(0.,|p|p.0));}
    }
    /// The pointer left the page or its gesture was cancelled.
    pub fn pointer_leave(&mut self){self.mouse=None;self.app.pointer_cancel();}
    pub fn cursor(&self)->String{match self.app.cursor(self.mouse){Cursor::Hidden=>"none",Cursor::Arrow=>"default",Cursor::Hand=>"pointer"}.into()}
    pub fn music_level(&self)->f64{presskit_core::sound::MUSIC_LEVEL}
    pub fn install_background(&mut self,bytes:&[u8])->Result<(),JsValue>{self.background=Some(BackgroundArt::new(BackgroundTimeline::read(bytes).map_err(error)?));Ok(())}
    pub fn install_foreground(&mut self,bytes:&[u8])->Result<bool,JsValue>{let art=ForegroundArt::new(ForegroundTimeline::read(bytes).map_err(error)?);let menu_required=art.needs_menu();self.foreground=Some(art);Ok(menu_required)}
    pub fn install_menu(&mut self,bytes:&[u8])->Result<(),JsValue>{self.foreground.as_mut().ok_or_else(||JsValue::from_str("foreground missing"))?.install_menu(bytes).map_err(error)}
    pub fn install_launcher(&mut self,bytes:&[u8])->Result<(),JsValue>{if bytes.starts_with(b"PKL2"){self.native_launcher=Some(presskit_renderer::launcher::LauncherArt::read(bytes,&self.renderer,&self.device,&self.queue).map_err(error)?);}else{let pack=ControlPack::read_launcher(bytes).map_err(error)?;self.launcher=pack.launcher_layers(&self.renderer,&self.device,&self.queue);}Ok(())}
    pub fn install_controls(&mut self,bytes:&[u8])->Result<(),JsValue>{self.pack=Some(ControlPack::read(bytes).map_err(error)?);self.controls.clear();Ok(())}
    pub fn key(&mut self,key:&str){match key{
        "Enter" if self.app.scene()==Scene::Launcher=>self.app.activate(Hit::Accept,0.),
        "Escape" if self.app.scene()==Scene::Intro=>self.media_complete(),
        "Escape"=>self.app.activate(Hit::Close,0.),"ArrowLeft" if self.input_ready()=>self.app.activate(Hit::Previous,0.),"ArrowRight" if self.input_ready()=>self.app.activate(Hit::Next,0.)," "=>self.app.activate(Hit::PlayPause,0.),_=>{}}}
    pub fn media_complete(&mut self){self.app.media_complete();self.video=None;}
    pub fn xml_loaded(&mut self,paths:Array){if self.app.scene()!=Scene::Gallery||self.app.rewinding{return;}self.app.xml_loaded(paths.iter().filter_map(|v|v.as_string()).filter(|v|v.starts_with("payload/screens/")&&!v.contains("..")).collect());}
    pub fn effects(&mut self)->Array{
        let out=Array::new();for e in self.app.effects(){let p=match e{
            Effect::Fullscreen=>pair("fullscreen",""),Effect::Quit=>pair("quit",""),Effect::Play(p)=>{self.video=None;pair("play",p)},Effect::StopVideo=>{self.video=None;pair("stop","")},Effect::ToggleVideo=>pair("toggle",""),Effect::Seek(v)=>pair("seek",&v.to_string()),Effect::Music(on)=>pair("music",if on{"1"}else{"0"}),Effect::Sound(cue)=>pair("sound",&cue.encode()),Effect::Open(p)=>pair("open",p),Effect::ReadXml(p)=>{self.photo.clear();pair("xml",p)},Effect::Image(p)=>{self.photo=p.clone();pair("image",&p)}};out.push(&p);}out
    }
    fn foreground_on(&self)->bool{self.layered&&self.foreground.is_some()&&matches!(self.app.scene(),Scene::Transition|Scene::Welcome|Scene::Wallpapers|Scene::Videos|Scene::Screens)}
    fn plan(&self)->AssetPlan{
        let mut p=AssetPlan::for_app(&self.app,self.layered,&self.photo);
        if let Some(bg)=&self.background{for i in bg.missing(){p.ahead.insert(0,format!("art/background-source/{i}.jpg"));}}
        if let Some(fg)=&self.foreground{
            p.current.retain(|s|!s.starts_with("art/foreground/"));
            p.ahead.retain(|s|!s.starts_with("art/foreground/"));
            if self.foreground_on(){
                for i in fg.missing_frame(self.app.frame){p.current.push(format!("art/foreground-source/{}",fg.filename(i)));}
                // Only fetch a short horizon. The rest of the foreground is not
                // needed to navigate the menu and must not starve visible frames.
                for step in 1..=2u16{
                    let frame=if self.app.rewinding{self.app.frame.saturating_sub(step)}else{self.app.frame.saturating_add(step)};
                    if (1..=105).contains(&frame){for i in fg.missing_frame(frame){p.ahead.push(format!("art/foreground-source/{}",fg.filename(i)));}}
                }
            }
        }
        // Warm the settled menu frames during idle/menu playback. Do not
        // request a single intentionally blank transition as a navigation target.
        if matches!(self.app.scene(),Scene::Launcher|Scene::Intro|Scene::Welcome|Scene::Wallpapers|Scene::Videos|Scene::Screens){
            for target in [81,91,101]{p.ahead.extend(self.menu_target_missing(target));}
        }
        if self.pack.is_some(){p.current.retain(|s|!s.contains("_controls/"));p.ahead.retain(|s|!s.contains("_controls/"));}
        if self.native_launcher.is_some(){p.current.retain(|s|s!="art/launcher/1.png");p.ahead.retain(|s|s!="art/launcher/1.png");}
        p
    }
    fn menu_target_missing(&self,target:u16)->Vec<String>{
        if let Some(fg)=&self.foreground{
            fg.missing_frame(target).into_iter().map(|i|format!("art/foreground-source/{}",fg.filename(i))).collect()
        }else{
            let path=format!("art/{}/{}.png",if self.layered{"foreground"}else{"presskit"},target);
            if self.images.contains_key(&path){vec![]}else{vec![path]}
        }
    }
    fn paths(&self)->Vec<String>{self.plan().current}
    pub fn needed(&self)->Array{
        let mut paths=self.paths();
        if let Some(target)=self.pending_menu.and_then(|h|self.app.steady_menu_frame(h)){
            paths.extend(self.menu_target_missing(target));
        }
        paths.into_iter().filter(|p|!self.images.contains_key(p)).map(JsValue::from).collect()
    }
    pub fn prefetch(&self)->Array{self.plan().ahead.into_iter().filter(|p|!self.images.contains_key(p)).map(JsValue::from).collect()}
    pub fn ready(&self)->bool{self.paths().iter().all(|p|self.images.contains_key(p))&&(!self.layered||self.app.frame<56||matches!(self.app.scene(),Scene::Gallery|Scene::Video)||self.background.as_ref().is_some_and(|b|b.ready()))}
    fn input_ready(&self)->bool{
        let scene=self.app.scene();if scene==Scene::Gallery&&self.photo.is_empty(){return false;}
        self.ready()
    }
    /// Explicit diagnostic only: resolve the actual GPU stage into tightly
    /// packed RGBA bytes. Never hold a mutable WebPlayer borrow across await.
    pub fn capture_stage(&self)->Result<js_sys::Promise,JsValue>{
        let t=self.renderer.stage_texture().ok_or_else(||JsValue::from_str("No rendered stage"))?;
        let mut e=self.device.create_command_encoder(&Default::default());
        let capture=Capture::encode(&self.device,&mut e,&t);
        self.queue.submit([e.finish()]);Ok(capture.promise())
    }
    pub fn request_surface_capture(&mut self)->bool{
        self.surface_capture=None;
        self.capture_requested=self.config.usage.contains(wgpu::TextureUsages::COPY_SRC);
        self.capture_requested
    }
    pub fn take_surface_capture(&mut self)->Result<js_sys::Promise,JsValue>{
        self.surface_capture.take().map(Capture::promise).ok_or_else(||JsValue::from_str("Surface capture unavailable"))
    }
    pub fn cache_bytes(&self)->f64{self.images.values().map(|(l,_)|u64::from(l.texture.width())*u64::from(l.texture.height())*4).sum::<u64>() as f64}
    fn visible_paths(&mut self)->Vec<String>{
        let mut paths=self.paths();
        for p in &mut paths{
            let last=if p.starts_with("art/foreground/")||p.starts_with("art/presskit/"){&mut self.last_foreground}else{continue;};
            if self.images.contains_key(p){*last=Some(p.clone());}else if let Some(previous)=last.as_ref().filter(|s|self.images.contains_key(*s)){*p=previous.clone();}
        }paths
    }
    pub fn upload(&mut self,path:String,bitmap:ImageBitmap){
        let rect=if path=="art/launcher/1.png"{[390.,210.,500.,300.]}else if path.contains("_controls/"){[200.,self.app.controls.y as f32,880.,90.]}else{[0.,0.,1280.,720.]};
        let layer=self.renderer.external_layer(&self.device,&self.queue,wgpu::ExternalImageSource::ImageBitmap(bitmap),rect);
        if let Some(i)=path.strip_prefix("art/background-source/").and_then(|s|s.strip_suffix(".jpg")).and_then(|s|s.parse::<usize>().ok()){if let Some(bg)=&mut self.background{let _=bg.install(i,layer);}return;}
        if let Some(i)=path.strip_prefix("art/foreground-source/").and_then(|s|s.strip_suffix(".png").or_else(||s.strip_suffix(".jpg"))).and_then(|s|s.parse::<usize>().ok()){if let Some(fg)=&mut self.foreground{let _=fg.install(i,layer);}return;}
        self.serial+=1;self.images.insert(path,(layer,self.serial));
        while self.images.len()>32||self.cache_bytes()>96.*1024.*1024.{let used=self.paths();let victim=self.images.iter().filter(|(k,_)|!used.contains(k)&&self.last_foreground.as_ref()!=Some(*k)).min_by_key(|(_,(_,s))|*s).map(|(k,_)|k.clone());if let Some(key)=victim{self.images.remove(&key);}else{break;}}
    }
    pub fn draw(&mut self,video:HtmlVideoElement,stamp:f64)->Result<(),JsValue>{
        let (hit,pressed)=self.app.visual(self.mouse);
        let media=matches!(self.app.scene(),Scene::Intro|Scene::Video)&&!self.app.playing;
        let paused=video.paused();let progress=if video.duration().is_finite()&&video.duration()>0.{(video.current_time()/video.duration()).clamp(0.,1.) as f32}else{0.};
        if media&&video.ready_state()>=2&&video.video_width()>0&&(self.video.is_none()||stamp!=self.video_stamp){
            self.video_stamp=stamp;
            let source=wgpu::ExternalImageSource::HTMLVideoElement(video.clone());
            if self.video.as_ref().is_some_and(|v|v.texture.width()==source.width()&&v.texture.height()==source.height()){
                Renderer::copy_external(&self.queue,self.video.as_ref().unwrap(),source);
            }else{self.video=Some(self.renderer.external_layer(&self.device,&self.queue,source,[0.,0.,1280.,720.]));}
        }
        if matches!(self.app.scene(),Scene::Video|Scene::Gallery){
            let gallery=self.app.scene()==Scene::Gallery;let text=if gallery{self.app.gallery.counter()}else{self.media_time(video.current_time(),if video.duration().is_finite(){video.duration()}else{0.})};
            let states=presskit_core::control_states(hit,pressed);
            self.controls.update(self.pack.as_ref(),&self.renderer,&self.device,&self.queue,ControlVisual{y:self.app.controls.y as f32,gallery,paused,progress,text,states});
        }else{self.controls.clear();}
        let fg_on=self.foreground_on();if fg_on{self.foreground.as_mut().unwrap().update(&self.renderer,&self.queue,self.app.frame);}
        if fg_on{let selected=match hit{Hit::Trailer(id)|Hit::Thumbnail(id)|Hit::Wallpaper(id)=>id,Hit::Quit=>255,Hit::Website=>240,Hit::Screens=>241,Hit::Videos=>242,Hit::Wallpapers=>243,_=>0};self.foreground.as_mut().unwrap().update_menu(&self.renderer,&self.device,&self.queue,selected,pressed);}
        if self.app.scene()==Scene::Launcher{if let Some(a)=&mut self.native_launcher{let selected=match hit{Hit::Accept=>1,Hit::Decline=>2,_=>0};a.update(&self.renderer,&self.queue,selected,pressed);}}
        let paths=self.visible_paths();self.serial+=1;
        for p in &paths{if let Some((layer,used))=self.images.get_mut(p){*used=self.serial;if p.contains("_controls/")&&self.control_y!=self.app.controls.y as f32{self.renderer.reposition(&self.device,layer,[200.,self.app.controls.y as f32,880.,90.]);}}}
        self.control_y=self.app.controls.y as f32;
        let frame=match self.surface.get_current_texture(){Ok(f)=>f,Err(wgpu::SurfaceError::Lost|wgpu::SurfaceError::Outdated)=>{self.surface.configure(&self.device,&self.config);return Ok(());},Err(e)=>return Err(error(e))};
        let view=frame.texture.create_view(&wgpu::TextureViewDescriptor::default());let mut encoder=self.device.create_command_encoder(&Default::default());
        let stage=Stage::fit(self.config.width.into(),self.config.height.into());let mut layers=vec![];let mut filters=vec![];
        if self.layered&&self.app.frame>=56&&!matches!(self.app.scene(),Scene::Video|Scene::Gallery){if let Some(bg)=&mut self.background{bg.update(&self.renderer,&self.device,&self.queue,self.app.background.frame);layers.extend(bg.layers(self.app.background.frame));}}
        if fg_on{let (fg,spans)=self.foreground.as_ref().unwrap().layers_and_filters();let offset=layers.len();filters.extend(spans.into_iter().map(|mut s|{s.start+=offset;s.end+=offset;s}));layers.extend(fg);}
        if media{if let Some(v)=&self.video{layers.push(v);}}
        for p in paths{if p=="art/launcher/1.png"&&self.native_launcher.is_some(){continue;}if let Some((layer,_))=self.images.get(&p){layers.push(layer);}}
        if self.app.scene()==Scene::Launcher{if let Some(a)=&self.native_launcher{layers.extend(a.layers());}else if self.images.contains_key("art/launcher/1.png"){layers.extend(self.launcher.iter());}}
        layers.extend(self.controls.layers().iter());
        self.renderer.render_filtered(&mut encoder,&view,&layers,&filters,[stage.x as f32,stage.y as f32,(1280.*stage.scale) as f32,(720.*stage.scale) as f32]);
        if std::mem::take(&mut self.capture_requested){self.surface_capture=Some(Capture::encode(&self.device,&mut encoder,&frame.texture));}
        self.queue.submit([encoder.finish()]);frame.present();Ok(())
    }
}


/// Run the actual shared application logic inside the compiled WASM module,
/// without creating a GPU surface. This is not a browser graphics test.
#[wasm_bindgen]
pub fn wasm_core_smoke()->bool{
    let mut app=App::default();app.activate(Hit::Accept,0.);
    if !app.effects().contains(&Effect::Play(presskit_core::INTRO)){return false;}
    app.media_complete();for _ in 0..74{app.tick();}
    if app.scene()!=Scene::Welcome{return false;}
    app.activate(Hit::Videos,0.);for _ in 0..5{app.tick();}
    app.activate(Hit::Trailer(4),0.);for _ in 0..4{app.tick();}
    if app.scene()!=Scene::Video||!app.effects().contains(&Effect::Play(presskit_core::trailer(4).unwrap())){return false;}
    app.media_complete();for _ in 0..4{app.tick();}
    app.activate(Hit::Screens,0.);for _ in 0..5{app.tick();}
    app.activate(Hit::Thumbnail(20),0.);for _ in 0..4{app.tick();}
    app.xml_loaded((1..=20).map(|i|format!("payload/screens/{i}.jpg")).collect());
    let plan=AssetPlan::for_app(&app,true,"payload/screens/20.jpg");
    app.activate(Hit::Previous,0.);
    app.scene()==Scene::Gallery&&app.gallery.counter()=="19 / 20"&&plan.ahead.contains(&"payload/screens/19.jpg".into())
}

 
/// Validate the actual runtime asset table in WASM without requiring a GPU adapter.
#[wasm_bindgen]
pub fn wasm_validate_foreground(timeline:&[u8], menu:&[u8])->Result<u32,JsValue>{
    let t=ForegroundTimeline::read(timeline).map_err(error)?;
    let jpeg_count=(0..t.count()).filter(|&i|t.filename(i).ends_with(".jpg")).count() as u32;
    let mut art=ForegroundArt::new(t);
    if art.needs_menu(){art.install_menu(menu).map_err(error)?;}
    Ok(jpeg_count)
}

#[wasm_bindgen]
pub fn wasm_steady_menu_smoke()->bool{
    let mut app=App::default();app.launched=true;app.frame=75;
    for (hit,target) in [(Hit::Wallpapers,81),(Hit::Videos,91),(Hit::Screens,101),(Hit::Videos,91),(Hit::Wallpapers,81)]{
        if !app.activate_steady_menu(hit)||app.frame!=target||app.playing{return false;}
        for _ in 0..5{app.tick();if app.frame!=target{return false;}}
    }
    true
}
