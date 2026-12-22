#!/usr/bin/env python3
"""Build everything the C++ player needs from the verified originals, offline.

    python3 tools/export_player_art.py <originals> <output> --ffdec <ffdec.jar>

<originals> is the directory written by tools/fetch_payload.py --dest. FFDec only
rasterizes artwork; the SWFs exported here have their scripts removed.
"""
import argparse,shutil,subprocess,sys,tempfile
from pathlib import Path
TOOLS=Path(__file__).resolve().parent
sys.path[:0]=[str(TOOLS),str(TOOLS/"swf")]
from prepare_player_assets import normalize,sound_export
from fetch_originals import config
import hashlib
MENUS=(75,81,91,101)
# FLVPlayback skins named by the original PlayButton, PauseButton and SeekBar.
SKINS={162:"pause_up",166:"pause_over",168:"pause_down",171:"play_up",173:"play_over",175:"play_down",182:"seek_handle"}
def main():
    ap=argparse.ArgumentParser();ap.add_argument("originals",type=Path);ap.add_argument("output",type=Path)
    ap.add_argument("--ffdec",type=Path,required=True);a=ap.parse_args()
    originals,art=a.originals.resolve(),a.output.resolve()/"art"
    if a.output.resolve()==originals or originals in a.output.resolve().parents:raise ValueError("use a separate output directory")
    swf={}
    for spec in config()["swf"]:
        path=originals/spec["key"].split("/",1)[1];swf[spec["id"]]=path
        if hashlib.sha256(path.read_bytes()).hexdigest()!=spec["sha256"]:raise ValueError(f"wrong original: {path}")
    def ffdec(kind,out,source,*options):
        subprocess.run(["java","-Djava.awt.headless=true","-jar",str(a.ffdec),*options,"-format",f"{kind}:{'ttf' if kind=='font' else 'png'}","-export",kind,str(out),str(source)],check=True,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    with tempfile.TemporaryDirectory() as t:
        t=Path(t);subprocess.run([sys.executable,str(TOOLS/"swf"/"layers.py"),str(swf["presskit"]),str(t/"swf")],check=True)
        ffdec("frame",t/"launcher",swf["launcher"]);normalize(t/"launcher",art/"launcher",1)
        for name,count in (("foreground",105),("background",221),("video_controls",1),("gallery_controls",1)):
            ffdec("frame",t/name,t/"swf"/f"{name}.swf","-ignorebackground");normalize(t/name,art/name,count)
        for state in ("over","down"):
            name=f"foreground_{state}";ffdec("frame",t/name,t/"swf"/f"{name}.swf","-ignorebackground","-select",",".join(map(str,MENUS)))
            (art/name).mkdir(parents=True,exist_ok=True);found={int(p.stem):p for p in (t/name).rglob("*.png")}
            if set(found)!=set(MENUS):raise ValueError(f"{name}: exported {sorted(found)}")
            for i,p in found.items():shutil.copyfile(p,art/name/f"{i}.png")
            for controls in ("video_controls","gallery_controls"):
                ffdec("frame",t/f"{controls}_{state}",t/"swf"/f"{controls}_{state}.swf","-ignorebackground");normalize(t/f"{controls}_{state}",art/f"{controls}_{state}",1)
        ffdec("sprite",t/"skins",swf["presskit"],"-selectid",",".join(map(str,SKINS)));(art/"skins").mkdir(parents=True,exist_ok=True)
        for i,name in SKINS.items():
            (source,)=(t/"skins").glob(f"DefineSprite_{i}*/1.png");shutil.copyfile(source,art/"skins"/f"{name}.png")
        ffdec("font",t/"font",swf["presskit"],"-selectid","30")
        (font,)=(t/"font").glob("30_*.ttf");shutil.copyfile(font,art/"skins"/"counter.ttf")
    sound_export(swf["presskit"],art/"sounds")
    shutil.copytree(originals/"payload",a.output.resolve()/"payload",dirs_exist_ok=True)
    print("Prepared original artwork, button states, component skins, sounds and media")
if __name__=="__main__":main()
