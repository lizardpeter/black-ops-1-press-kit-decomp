function checkCounter() {
    counter++;
    if (counter == 50) {
        resetCounter();
        clearInterval(myInterval);
        Mouse.hide();
        Vmouse = 0;
    }
}
function resetCounter() {
    counter = 0;
}
function loadXML(loaded) {
    if (loaded) {
        xmlNode = this.firstChild;
        image = [];
        description = [];
        total = xmlNode.childNodes.length;
        i = 0;
        while (i < total) {
            image[i] = xmlNode.childNodes[i].childNodes[0].firstChild.nodeValue;
            i++;
        }
        firstImage();
    } else {
        content = "file not loaded!";
    }
}
function nextImage() {
    if (scr < total - 1) {
        scr++;
        if (loaded == filesize) {
            picture._alpha = 1;
            picture.loadMovie(image[scr], 1);
            picture_num();
        }
    }
}
function prevImage() {
    if (scr > 0) {
        scr--;
        picture._alpha = 1;
        picture.loadMovie(image[scr], 1);
        picture_num();
    }
}
function firstImage() {
    if (loaded == filesize) {
        picture._alpha = 1;
        picture.loadMovie(image[scr], 1);
        picture_num();
    }
}
function picture_num() {
    scrctrl.pos = scr + 1 + " / " + total;
}
stop();
nav._visible = false;
Xclose._visible = false;
Mouse.hide();
Vmouse = 0;
Mouse.addListener(this);
onMouseMove = function() {
    Mouse.show();
    Vmouse = 1;
    counter = 0;
};
onMouseDown = function() {
    Mouse.show();
    Vmouse = 1;
    counter = 0;
};
control.onEnterFrame = function() {
    if (Vmouse == 1) {
        checkCounter();
        _root.ypos = _root.h - (_root.h - 720) / 2 - 100;
    } else {
        _root.ypos = _root.h - (_root.h - 720) / 2 + 50;
    }
};
_root.ypos = _root.h - (_root.h - 720) / 2 - 100;
scrctrl.close.onRelease = function() {
    control.onEnterFrame = stopRoll2;
};
_root.ypos = _root.h - (_root.h - 720) / 2 - 100;
scrctrl.onEnterFrame = function() {
    this._y -= Math.ceil((this._y - _root.ypos) / 5);
    ymouse = _ymouse + (_root.h - 720) / 2;
};
picture._width = Stage.width;
picture._height = Stage.width * 0.5625;
picture._x = -(_root.w - 1280) / 2;
picture._y = -(_root.h - 720) / 2 + (_root.h - picture._height) / 2;
xmlData = new XML();
xmlData.ignoreWhite = true;
xmlData.onLoad = loadXML;
xmlData.load("payload/screens/screens.xml");
listen = new Object();
listen.onKeyDown = function() {
    if (Key.getCode() == 37) {
        prevImage();
    } else if (Key.getCode() == 39) {
        nextImage();
    }
};
Key.addListener(listen);
scrctrl.previous_btn.onRelease = function() {
    prevImage();
};
scrctrl.next_btn.onRelease = function() {
    nextImage();
};
control.onEnterFrame = function() {
    filesize = picture.getBytesTotal();
    loaded = picture.getBytesLoaded();
    preloader._visible = true;
    if (loaded != filesize) {
        preloader.preload_bar._xscale = 100 * loaded / filesize;
    } else {
        preloader._visible = false;
        if (picture._alpha < 500) {
            picture._alpha += 5;
        }
    }
};
