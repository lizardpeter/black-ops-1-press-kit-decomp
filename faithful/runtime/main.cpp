#include "presskit/timeline.hpp"
#ifdef PRESSKIT_ENHANCED_CPP
#include "presskit/enhanced.hpp"
#endif
#include "presskit/hit_test.hpp"
#include "presskit/background.hpp"
#include "presskit/sound.hpp"
#include <QApplication>
#include <QWidget>
#include <QPainter>
#include <QMediaPlayer>
#include <QAudioOutput>
#include <QAudioDevice>
#include <QMediaDevices>
#include <QVideoSink>
#include <QVideoFrame>
#include <QDesktopServices>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QXmlStreamReader>
#include <QTimer>
#include <QElapsedTimer>
#include <QMouseEvent>
#include <QKeyEvent>
#include <QCache>
#include <QFontDatabase>
#include <memory>
#include <QDebug>
#include <algorithm>
#include <cstdlib>
using namespace presskit;
static QString qs(std::string_view s){return QString::fromUtf8(s.data(),qsizetype(s.size()));}

class PressKit : public QWidget {
    QString root;
    Launcher launcher;
    Timeline timeline;
    Background background;
    QMediaPlayer player;
    QAudioOutput audio;
    // Each cue has its own voice, like Flash event sounds, so they can overlap.
    struct Voice { Cue cue; QAudioOutput output; QMediaPlayer player; bool started=false; };
    std::vector<std::unique_ptr<Voice>> voices;
#ifdef PRESSKIT_ENHANCED_CPP
    QMediaPlayer music;
    QAudioOutput musicAudio;
#endif
    QVideoSink sink;
    QTimer timer;
    QElapsedTimer clock;
    QCache<int,QImage> frames{10}, backgroundFrames{10};
    // Settled frames and control bars with every button resting, over or down.
    QImage menuState[2]; int menuStateFrame=0;
    QImage videoChrome[3], galleryChrome[3], playSkin[3], pauseSkin[3], handleSkin;
    QFont counterFont;
    bool layered=false;
    QImage shell, videoImage, screenshot;
    bool launched=false,smoke=false,videoSeen=false;
    double frameCredit=0, controlsY=1356;
    std::optional<QPointF> mouse;
    Hit over{}, captured{};
    bool pressed=false, dragging=false;
    double dragOffset=0, dragFraction=0;
    QString error;
public:
    explicit PressKit(QString path,bool testing):root(QDir(path).absolutePath()),smoke(testing){
#ifdef PRESSKIT_ENHANCED_CPP
        setWindowTitle("Call of Duty: Black Ops — Press Kit (Enhanced C++)");
#else
        setWindowTitle("Call of Duty: Black Ops — Press Kit");
#endif
        resize(1280,720);setMouseTracking(true);setFocusPolicy(Qt::StrongFocus);
        shell.load(root+"/art/launcher/1.png");
        layered=QFileInfo::exists(root+"/art/foreground/75.png")&&QFileInfo::exists(root+"/art/background/221.png");
        const char* states[]{"","_over","_down"};const char* skins[]{"up","over","down"};
        for(int i=0;i<3;++i){
            videoChrome[i].load(root+"/art/video_controls"+states[i]+"/1.png");
            galleryChrome[i].load(root+"/art/gallery_controls"+states[i]+"/1.png");
            playSkin[i].load(root+"/art/skins/play_"+skins[i]+".png");
            pauseSkin[i].load(root+"/art/skins/pause_"+skins[i]+".png");
        }
        handleSkin.load(root+"/art/skins/seek_handle.png");
        const int font=QFontDatabase::addApplicationFont(root+"/art/skins/counter.ttf");
        if(font>=0&&!QFontDatabase::applicationFontFamilies(font).isEmpty())counterFont=QFont(QFontDatabase::applicationFontFamilies(font).first());
        counterFont.setPixelSize(16);
        connectAudio(player,audio);player.setVideoSink(&sink);audio.setMuted(smoke);
#ifdef PRESSKIT_ENHANCED_CPP
        // Bug B0002: loop the ambience as the original scripts meant to, at the
        // level the original plays that sound.
        connectAudio(music,musicAudio);musicAudio.setMuted(smoke);
        musicAudio.setVolume(float(cue_level(ambience_cue,0).left));
#endif
        connect(&sink,&QVideoSink::videoFrameChanged,this,[this](const QVideoFrame& frame){
            if(frame.isValid()){videoImage=frame.toImage();videoSeen=!videoImage.isNull();update();}
        });
        connect(&player,&QMediaPlayer::mediaStatusChanged,this,[this](QMediaPlayer::MediaStatus s){
            if(s==QMediaPlayer::EndOfMedia){
                if(timeline.scene()==Scene::intro)timeline.intro_complete();
                else timeline.video_complete();
                dispatch();
            }
        });
        connect(&player,&QMediaPlayer::errorOccurred,this,[this](QMediaPlayer::Error, const QString& msg){error=msg;qWarning()<<msg;update();});
        connect(&timer,&QTimer::timeout,this,[this]{advance();});
        clock.start();timer.start(10);
    }
    bool assetsReady(){
        if(shell.isNull()||shell.size()!=QSize(500,300))return false;
        if(!layered)return false;
        for(int i=1;i<=105;++i){QImage f(root+"/art/foreground/"+QString::number(i)+".png");if(f.isNull()||f.size()!=QSize(1280,720))return false;}
        for(int f:{75,81,91,101})for(const char* s:{"over","down"})if(!QFileInfo::exists(root+"/art/foreground_"+s+"/"+QString::number(f)+".png"))return false;
        for(int i=0;i<3;++i)if(videoChrome[i].isNull()||galleryChrome[i].isNull()||playSkin[i].isNull()||pauseSkin[i].isNull())return false;
        if(handleSkin.isNull())return false;
        for(auto p:{intro_path,*video_path(1),*video_path(2),*video_path(4),*video_path(5),*video_path(6)})
            if(!QFileInfo::exists(root+"/"+qs(p)))return false;
        return QFileInfo::exists(root+"/payload/screens/screens.xml");
    }
    void start(){if(launched)return;launcher.accept();launched=true;if(!smoke)showFullScreen();dispatch();update();}
    void smokeTest(){
        if(!assetsReady()){qCritical()<<"original assets missing or invalid";qApp->exit(2);return;}
        start();
        // Exercise a real original MP4 decode before switching to menu checks.
        auto* deadline=new QTimer(this);deadline->setSingleShot(true);
        connect(deadline,&QTimer::timeout,this,[]{qCritical()<<"No original intro video frame decoded";qApp->exit(3);});
        deadline->start(20000);
        auto* poll=new QTimer(this);
        connect(poll,&QTimer::timeout,this,[this,deadline,poll]{
            if(!videoSeen)return;deadline->stop();poll->stop();player.stop();
            timeline.intro_complete();
            for(int i=0;i<74;++i)timeline.tick();
            if(timeline.scene()!=Scene::welcome){qApp->exit(4);return;}
            timeline.navigate(WelcomeControl::wallpaper);for(int i=0;i<5;++i)timeline.tick();
            if(timeline.scene()!=Scene::wallpaper){qApp->exit(5);return;}
            timeline.navigate(WelcomeControl::screens);for(int i=0;i<5;++i)timeline.tick();
            if(!timeline.select_screenshot(20)){qApp->exit(6);return;}
            for(int i=0;i<4;++i)timeline.tick();dispatch();
            if(screenshot.isNull()||timeline.gallery.total!=20||timeline.gallery.index!=19){qApp->exit(7);return;}
            loadImage(timeline.gallery.previous_release());
            if(screenshot.isNull()||timeline.gallery.index!=18){qApp->exit(8);return;}
            timeline.close_media();for(int i=0;i<4;++i)timeline.tick();
            timeline.navigate(WelcomeControl::videos);for(int i=0;i<5;++i)timeline.tick();
            if(!timeline.select_video(4)){qApp->exit(9);return;}
            for(int i=0;i<4;++i)timeline.tick();videoSeen=false;dispatch();
            // Real trailer decode too, not only mocked host effect.
            deadline->start(20000);
            auto* p2=new QTimer(this);
            connect(p2,&QTimer::timeout,this,[this,p2,deadline]{
                if(!videoSeen)return;p2->stop();deadline->stop();player.stop();
                qInfo()<<"Original launcher, 105 frames, intro decode, menu transitions, 20-entry XML, gallery and trailer decode passed";
                qApp->exit(0);
            });p2->start(50);
        });poll->start(50);
    }
    // Scripted tour through real mouse events, saving each screen for review.
    void capture(QString dir){
        QDir().mkpath(dir);auto* t=new QTimer(this);auto step=std::make_shared<int>(0);
        auto send=[this](QEvent::Type type,double x,double y){
            const double s=std::min(width()/1280.0,height()/720.0);QPointF q((width()-1280*s)/2+x*s,(height()-720*s)/2+y*s);
            QMouseEvent e(type,q,mapToGlobal(q),type==QEvent::MouseMove?Qt::NoButton:Qt::LeftButton,type==QEvent::MouseButtonPress?Qt::LeftButton:Qt::NoButton,Qt::NoModifier);
            QApplication::sendEvent(this,&e);
        };
        auto click=[=](double x,double y){send(QEvent::MouseMove,x,y);send(QEvent::MouseButtonPress,x,y);send(QEvent::MouseButtonRelease,x,y);};
        auto save=[=,this](const char* name){repaint();if(!grab().save(dir+"/"+name+".png"))qApp->exit(12);};
        connect(t,&QTimer::timeout,this,[=,this]{
            switch((*step)++){
            case 0:click(533,436);break;
            case 1:save("intro");player.stop();timeline.intro_complete();break;
            case 11:send(QEvent::MouseMove,700,15);save("welcome");send(QEvent::MouseMove,327,190);save("nav-over");send(QEvent::MouseButtonPress,327,190);save("nav-down");
                   send(QEvent::MouseMove,700,15);send(QEvent::MouseButtonRelease,700,15);if(timeline.scene()!=Scene::welcome)qApp->exit(10);click(327,310);break;
            case 12:send(QEvent::MouseMove,620,250);save("trailer-over");click(620,250);break;
            case 14:send(QEvent::MouseMove,640,600);break;
            case 15:send(QEvent::MouseMove,245,controlsY+15);save("video-controls");
                   {const double x=seek_handle_x(position());send(QEvent::MouseMove,x,controlsY+52);send(QEvent::MouseButtonPress,x,controlsY+52);send(QEvent::MouseMove,640,controlsY+52);send(QEvent::MouseButtonRelease,640,controlsY+52);}break;
            case 16:send(QEvent::MouseMove,650,600);save("video-seeked");if(std::abs(position()-.5)>.1){qCritical()<<"seek failed"<<position();qApp->exit(11);}click(1010,controlsY+15);break;
            case 17:click(327,430);break;
            case 18:send(QEvent::MouseMove,580,200);save("thumbnail-over");click(580,200);break;
            case 19:send(QEvent::MouseMove,640,600);break;
            case 20:send(QEvent::MouseMove,420,controlsY+15);save("gallery-controls");qApp->exit(timeline.gallery.total==20?0:13);break;
            }
        });t->start(1000);
    }
protected:
    void paintEvent(QPaintEvent*) override {
        QPainter p(this);p.fillRect(rect(),Qt::black);p.setRenderHint(QPainter::SmoothPixmapTransform);
        const double s=std::min(width()/1280.0,height()/720.0);
        p.translate((width()-1280*s)/2,(height()-720*s)/2);p.scale(s,s);
        if(!launched){p.drawImage(QRectF(390,210,500,300),shell);return;}
        auto scene=timeline.scene();
        if(scene==Scene::intro||scene==Scene::video_player){
            if(!videoImage.isNull())p.drawImage(QRectF(0,0,1280,720),videoImage);
        }else if(scene==Scene::gallery){
            if(!screenshot.isNull())p.drawImage(QRectF(0,0,1280,720),screenshot);
        }else {
            if(layered&&timeline.frame>=56){
                if(!backgroundFrames.contains(background.frame))backgroundFrames.insert(background.frame,new QImage(root+"/art/background/"+QString::number(background.frame)+".png"));
                if(auto* img=backgroundFrames.object(background.frame))p.drawImage(QRectF(0,0,1280,720),*img);
            }
            if(!frames.contains(timeline.frame)){
                auto* img=new QImage(root+(layered?"/art/foreground/":"/art/presskit/")+QString::number(timeline.frame)+".png");
                frames.insert(timeline.frame,img);
            }
            if(auto* img=frames.object(timeline.frame))p.drawImage(QRectF(0,0,1280,720),*img);
            const auto [h,down]=visual();const auto area=bounds(h);
            if(!area.isEmpty()){
                if(menuStateFrame!=timeline.frame){
                    menuStateFrame=timeline.frame;const auto file="/"+QString::number(timeline.frame)+".png";
                    menuState[0].load(root+"/art/foreground_over"+file);menuState[1].load(root+"/art/foreground_down"+file);
                }
                // Replace the button's pixels: its resting art must not show through.
                p.save();p.setClipRect(area);
                if(layered)if(auto* bg=backgroundFrames.object(background.frame))p.drawImage(QRectF(0,0,1280,720),*bg);
                p.drawImage(QRectF(0,0,1280,720),menuState[down]);p.restore();
            }
        }
        if(scene==Scene::video_player||scene==Scene::gallery)drawControls(p,scene);
        if(!error.isEmpty()){p.setPen(Qt::white);p.drawText(QRectF(40,40,1200,80),Qt::TextWordWrap,error);}
    }
    void mouseMoveEvent(QMouseEvent* e) override{
        mouse=e->position();activity();
        if(dragging){
            dragFraction=seek_fraction(stage(*mouse).x()-dragOffset);
            player.setPosition(qint64(player.duration()*dragFraction));
        }else if(!pressed)enter(hit(*mouse));
        updateCursor();update();
    }
    void leaveEvent(QEvent*) override{if(!pressed){mouse.reset();over={};}update();}
    void mousePressEvent(QMouseEvent* e) override{
        if(e->button()!=Qt::LeftButton)return;
        mouse=e->position();activity();
        over=captured=hit(*mouse);pressed=true;
        if(auto cue=press_cue(captured))play(*cue);
        if(captured.kind==HitKind::seek&&player.duration()>0){
            const double x=stage(*mouse).x(),handle=seek_handle_x(position());
            if(std::abs(x-handle)<=37.5){dragging=true;dragOffset=x-handle;dragFraction=position();}
#ifdef PRESSKIT_ENHANCED_CPP
            else{dragging=true;dragOffset=0;dragFraction=seek_fraction(x);player.setPosition(qint64(player.duration()*dragFraction));}
#endif
        }
        update();
    }
    void mouseReleaseEvent(QMouseEvent* e) override{
        if(e->button()!=Qt::LeftButton||!pressed)return;
        mouse=e->position();activity();
        const auto h=hit(*mouse);const bool release=h.kind!=HitKind::none&&same(h,captured);
        pressed=dragging=false;
        if(!release)enter(h);
        over=h;
        // onRelease runs only when the press began on the same button.
        if(release)switch(h.kind){
        case HitKind::accept:start();break;
        case HitKind::decline:launcher.decline();close();break;
        case HitKind::wallpaper_menu:timeline.navigate(WelcomeControl::wallpaper);break;
        case HitKind::videos_menu:timeline.navigate(WelcomeControl::videos);break;
        case HitKind::screens_menu:timeline.navigate(WelcomeControl::screens);break;
        case HitKind::website:timeline.navigate(WelcomeControl::website);break;
        case HitKind::quit:timeline.navigate(WelcomeControl::close);break;
        case HitKind::wallpaper:timeline.select_wallpaper(h.id);break;
        case HitKind::trailer:timeline.select_video(h.id);break;
        case HitKind::thumbnail:timeline.select_screenshot(h.id);break;
        case HitKind::close_media:timeline.close_media();break;
        case HitKind::previous:loadImage(timeline.gallery.previous_release());break;
        case HitKind::next:loadImage(nextImage());break;
        case HitKind::play_pause:togglePlayback();break;
        default:break;
        }
        dispatch();updateCursor();update();
    }
    void keyPressEvent(QKeyEvent* e) override{
        if(!launched){if(e->key()==Qt::Key_Return)start();else if(e->key()==Qt::Key_Escape)close();return;}
        if(e->key()==Qt::Key_Escape){
            if(!timeline.close_media()){if(timeline.scene()==Scene::intro){player.stop();timeline.intro_complete();}else close();}
        }else if(timeline.scene()==Scene::gallery){
            if(e->key()==Qt::Key_Left)loadImage(timeline.gallery.key_down(37));
            else if(e->key()==Qt::Key_Right)loadImage(nextImage());
        }else if(timeline.scene()==Scene::video_player&&e->key()==Qt::Key_Space){
            togglePlayback();
        }
        dispatch();update();
    }
private:
    // Qt's FFmpeg backend crashes rendering to a machine without any sound device.
    static void connectAudio(QMediaPlayer& p,QAudioOutput& out){if(!QMediaDevices::audioOutputs().isEmpty())p.setAudioOutput(&out);}
    static bool same(const Hit& a,const Hit& b){return a.kind==b.kind&&a.id==b.id;}
    bool inPlayer() const{return launched&&(timeline.scene()==Scene::video_player||timeline.scene()==Scene::gallery);}
    void activity(){if(inPlayer())timeline.controls.mouse_activity();}
    void enter(const Hit& h){if(same(h,over))return;over=h;if(auto cue=hover_cue(h))play(*cue);}
    double position() const{return player.duration()>0?double(player.position())/player.duration():0;}
    void togglePlayback(){if(player.playbackState()==QMediaPlayer::PlayingState)player.pause();else player.play();}
    // Button to draw as hovered and whether it is held; while one button is
    // captured no other button reacts.
    std::pair<Hit,bool> visual() const{
        const Hit h=mouse?hit(*mouse):Hit{};
        if(!pressed)return {h,false};
        return same(h,captured)?std::pair{h,true}:std::pair{Hit{},false};
    }
    // Drawn area of a menu button: the original masks and button shapes.
    QRectF bounds(const Hit& h) const{
        switch(h.kind){
        case HitKind::wallpaper_menu:return {232,137,190,110};
        case HitKind::videos_menu:return {232,259,190,110};
        case HitKind::screens_menu:return {232,381,190,110};
        case HitKind::website:return {233,542,188,54};
        case HitKind::quit:return {1089,24,21,21};
        case HitKind::wallpaper:{auto o=wallpaper_origin(h.id);return {o->x,o->y,87,29};}
        case HitKind::trailer:{auto o=trailer_origin(h.id);return {o->x,o->y,172,96};}
        case HitKind::thumbnail:{auto o=screenshot_origin(h.id);return {o->x,o->y,102,90};}
        default:return {};
        }
    }
    void updateCursor(){
        bool hidden=false;
        if(launched)hidden=inPlayer()?!timeline.controls.cursor.mouse_visible:timeline.frame<75;
        const auto shape=hidden?Qt::BlankCursor:mouse&&hit(*mouse).kind!=HitKind::none?Qt::PointingHandCursor:Qt::ArrowCursor;
        if(cursor().shape()!=shape)setCursor(shape);
    }
    QPointF stage(QPointF p) const{
        double s=std::min(width()/1280.0,height()/720.0);
        if(s<=0)return {};
        return {(p.x()-(width()-1280*s)/2)/s,(p.y()-(height()-720*s)/2)/s};
    }
    Hit hit(QPointF p) const{
        auto pt=stage(p);
        if(!launched)return launcher_hit(pt.x()-390,pt.y()-210);
        if(timeline.scene()==Scene::gallery||timeline.scene()==Scene::video_player)
            return media_hit(timeline.scene(),pt.x(),pt.y(),controlsY);
        return menu_hit(timeline.scene(),pt.x(),pt.y());
    }
    void advance(){
        auto ms=clock.restart();updateVoices();if(!launched)return;
        frameCredit+=std::min<qint64>(ms,250);
        while(frameCredit>=1000.0/24){
            frameCredit-=1000.0/24;
            int old=timeline.frame;timeline.tick();
            if(old!=timeline.frame){
                if(timeline.frame==2)play(reel_cue);
                if(timeline.frame==56){
                    background=Background{};
#ifdef PRESSKIT_ENHANCED_CPP
                    startMusic();
#else
                    play(ambience_cue);
#endif
                }
                if(timeline.frame==95||timeline.frame==105)controlsY=timeline.frame==95?1356:1346;
                dispatch();
            }
            if(timeline.frame>=56)background.advance(1000.0/24);
            if(timeline.scene()==Scene::gallery||timeline.scene()==Scene::video_player){
                timeline.controls.enter_frame(720);
                controlsY=slide_step(controlsY,timeline.controls.target_y);
            }
        }
        updateCursor();update();
    }
    void play(const Cue& cue){
        auto v=std::make_unique<Voice>();v->cue=cue;
        connectAudio(v->player,v->output);v->output.setMuted(smoke);level(*v);
        v->player.setSource(QUrl::fromLocalFile(root+"/art/sounds/"+QString::number(cue.sound)+".mp3"));
        v->player.play();voices.push_back(std::move(v));
    }
    // Qt has one volume per output; the authored channels differ by at most 4%.
    static void level(Voice& v){
        const auto l=cue_level(v.cue,v.player.position()/1000.0);v.output.setVolume(float((l.left+l.right)/2));
    }
    void updateVoices(){
        for(auto& v:voices){level(*v);v->started|=v->player.playbackState()==QMediaPlayer::PlayingState;}
        std::erase_if(voices,[](const auto& v){
            const auto end=cue_end(v->cue);
            return v->player.error()!=QMediaPlayer::NoError||(end&&v->player.position()>=*end*1000)||(v->started&&v->player.playbackState()==QMediaPlayer::StoppedState);
        });
    }
#ifdef PRESSKIT_ENHANCED_CPP
    void startMusic(){
        if(music.playbackState()==QMediaPlayer::PlayingState)return;
        music.setLoops(QMediaPlayer::Infinite);music.setSource(QUrl::fromLocalFile(root+"/art/sounds/1.mp3"));music.play();
    }
#endif
    void play(std::string_view path){
        error.clear();videoImage=QImage{};videoSeen=false;
        player.setSource(QUrl::fromLocalFile(root+"/"+qs(path)));player.play();
    }
    void dispatch(){
        for(auto e:timeline.take_effects())switch(e.kind){
        case EffectKind::play_intro:case EffectKind::play_video:play(e.value);break;
        case EffectKind::stop_video:player.stop();videoImage=QImage{};break;
#ifdef PRESSKIT_ENHANCED_CPP
        case EffectKind::start_music:startMusic();break;
        case EffectKind::stop_music:music.stop();break;
#else
        // Bug B0002: frame 91 calls start/stop on `music`, which neither movie
        // ever defines, so in the original these calls do nothing.
        case EffectKind::start_music:case EffectKind::stop_music:break;
#endif
        case EffectKind::load_screens_xml:loadXml();break;
        case EffectKind::open_url:
            if(!smoke){auto s=qs(e.value);QDesktopServices::openUrl(s.startsWith("http")?QUrl(s):QUrl::fromLocalFile(root+"/"+s));}break;
        case EffectKind::quit:close();break;
        }
    }
    void loadXml(){
        QFile f(root+"/payload/screens/screens.xml");
        std::vector<std::string> images;
        if(!f.open(QIODevice::ReadOnly)){timeline.gallery.xml_loaded(false,images);return;}
        QXmlStreamReader xml(&f);
        while(!xml.atEnd()){
            xml.readNext();
            if(xml.isStartElement()&&xml.name()==QStringLiteral("image")){
                auto path=xml.readElementText();
                if(!path.startsWith("payload/screens/")||path.contains("..")){error="Invalid image path";return;}
                images.push_back(path.toStdString());
            }
        }
        auto r=timeline.gallery.xml_loaded(!xml.hasError(),images);loadImage(r);
    }
    std::optional<ImageRequest> nextImage(){
#ifdef PRESSKIT_ENHANCED_CPP
        return presskit::enhanced::next_when_ready(timeline.gallery);
#else
        return timeline.gallery.next_release();
#endif
    }
    void loadImage(const std::optional<ImageRequest>& r){
        if(!r||r->index<0||r->index>=int(timeline.gallery.images.size()))return;
        auto file=root+"/"+QString::fromStdString(timeline.gallery.images[r->index]);
        QImage image(file);
        if(image.isNull()){error="Could not load "+file;return;}
        screenshot=std::move(image);
        timeline.gallery.loaded=timeline.gallery.filesize=QFileInfo(file).size();
    }
    void drawControls(QPainter& p,Scene scene){
        const bool gallery=scene==Scene::gallery;
        const auto [h,down]=visual();const int state=h.kind==HitKind::none?0:down?2:1;
        p.save();p.translate(200,controlsY);
        const auto* chrome=gallery?galleryChrome:videoChrome;
        p.drawImage(QPointF(0,0),chrome[0]);
        auto button=[&](HitKind kind,const QRectF& area){
            if(h.kind!=kind)return;
            // Swap in the over/down pixels; the resting art must not show through.
            p.save();p.setClipRect(area);
            if(gallery){if(!screenshot.isNull())p.drawImage(QRectF(-200,-controlsY,1280,720),screenshot);}
            else if(!videoImage.isNull())p.drawImage(QRectF(-200,-controlsY,1280,720),videoImage);
            p.drawImage(QPointF(0,0),chrome[state]);p.restore();
        };
        button(HitKind::close_media,{760,-1,106,33});
        QString text;
        if(gallery){
            button(HitKind::previous,{14,-1,114,33});button(HitKind::next,{164,-1,117,33});
            text=QString::fromStdString(picture_num(timeline.gallery.index,timeline.gallery.total));
        }else{
            const auto* skin=player.playbackState()==QMediaPlayer::PlayingState?pauseSkin:playSkin;
            p.drawImage(QPointF(15,0),skin[h.kind==HitKind::play_pause?state:0]);
            const double at=dragging?dragFraction:position();
            p.drawImage(QPointF(seek_handle_x(at)-200-handleSkin.width()/2.0,48),handleSkin);
            text=QString::fromStdString(video_control_frame(controlsY,timeline.controls.target_y,player.position()/1000.0,player.duration()/1000.0).display);
        }
        // Original text fields: 16 px Molot, right edge 741, baseline 21/20.
        p.setFont(counterFont);p.setPen(gallery?QColor(17,31,41):QColor(Qt::black));
        p.drawText(QPointF(741-QFontMetricsF(counterFont).horizontalAdvance(text),gallery?20.1:21.1),text);
        p.restore();
    }
};

int main(int argc,char** argv){
    QApplication app(argc,argv);
    if(argc<2){qCritical()<<"Usage: presskit_player <prepared-original-assets-directory> [--smoke]";return 1;}
    const bool smoke=app.arguments().contains("--smoke");
    PressKit window(QString::fromLocal8Bit(argv[1]),smoke);window.show();
    if(const int i=app.arguments().indexOf("--capture");i>0&&i+1<app.arguments().size())window.capture(app.arguments()[i+1]);
    if(smoke)QTimer::singleShot(0,&window,[&]{window.smokeTest();});
    return app.exec();
}
