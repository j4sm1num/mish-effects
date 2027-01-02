// SPDX-License-Identifier: GPL-3.0-only
// Writes the project that is open in After Effects to a file that MISH Effects opens.
//
// Run it there: File > Scripts > Run Script File... It only reads, the project stays as it is.
// It writes what the official scripting interface tells, under the names it has there; what
// becomes of it is decided in crates/mish-interop/src/mishx. Every line of the file is one thing
// in JSON: the project, then its items, each composition followed by its layers, and at the end
// how many of them there were. A file without that end was cut off.
//
// ExtendScript is JavaScript of 1999: there is no JSON, no forEach and no let.

$.global.mishExport = (function () {
    var FORMAT = 1;
    // How long it works, in milliseconds, before After Effects gets its turn.
    var TURN = 100;

    var BLENDING = "NORMAL DISSOLVE DANCING_DISSOLVE DARKEN MULTIPLY COLOR_BURN CLASSIC_COLOR_BURN " +
        "LINEAR_BURN DARKER_COLOR ADD LIGHTEN SCREEN COLOR_DODGE CLASSIC_COLOR_DODGE LINEAR_DODGE " +
        "LIGHTER_COLOR OVERLAY SOFT_LIGHT HARD_LIGHT LINEAR_LIGHT VIVID_LIGHT PIN_LIGHT HARD_MIX " +
        "DIFFERENCE CLASSIC_DIFFERENCE EXCLUSION SUBTRACT DIVIDE HUE SATURATION COLOR LUMINOSITY " +
        "STENCIL_ALPHA STENCIL_LUMA SILHOUETE_ALPHA SILHOUETTE_LUMA ALPHA_ADD LUMINESCENT_PREMUL";
    var KINDS = "NO_VALUE ThreeD_SPATIAL ThreeD TwoD_SPATIAL TwoD OneD COLOR CUSTOM_VALUE MARKER " +
        "LAYER_INDEX MASK_INDEX SHAPE TEXT_DOCUMENT";
    var PULLDOWN = "OFF WSSWW SSWWW SWWWS WWWSS WWSSW WSSWW_24P_ADVANCE SSWWW_24P_ADVANCE " +
        "SWWWS_24P_ADVANCE WWWSS_24P_ADVANCE WWSSW_24P_ADVANCE";

    // What a layer has at its top. The first ones are written whole, because what was never
    // changed in them counts as well; the others only if something was.
    var WHOLE = ["ADBE Transform Group", "ADBE Mask Parade", "ADBE Effect Parade", "ADBE Audio Group",
        "ADBE Camera Options Group", "ADBE Light Options Group", "ADBE Text Properties",
        "ADBE Root Vectors Group"];
    var CHANGED = ["ADBE Layer Styles", "ADBE Material Options Group", "ADBE Plane Options Group",
        "ADBE Extrsn Options Group", "ADBE Displacement Options", "ADBE3D Material Parade",
        "ADBE Layer Overrides", "ADBE MTrackers"];

    // ---- JSON ----

    function quoted(text) {
        return '"' + text.replace(/["\\\u0000-\u001f\u007f-\uffff]/g, function (c) {
            return "\\u" + ("000" + c.charCodeAt(0).toString(16)).slice(-4);
        }) + '"';
    }

    function json(v) {
        var out = [];
        var i;
        if (v === null || v === undefined) {
            return "null";
        }
        if (typeof v === "string") {
            return quoted(v);
        }
        if (typeof v === "number") {
            return isFinite(v) ? String(v) : "null";
        }
        if (typeof v === "boolean") {
            return String(v);
        }
        if (v instanceof Array) {
            for (i = 0; i < v.length; i++) {
                out.push(json(v[i]));
            }
            return "[" + out.join(",") + "]";
        }
        for (i in v) {
            if (v.hasOwnProperty(i) && v[i] !== undefined) {
                out.push(quoted(i) + ":" + json(v[i]));
            }
        }
        return "{" + out.join(",") + "}";
    }

    // ---- Reading ----

    // Copies what `from` has under these names. What this version or this kind of thing does
    // not have is left out.
    function some(from, names, into) {
        names = names.split(" ");
        for (var i = 0; i < names.length; i++) {
            try {
                into[names[i]] = from[names[i]];
            } catch (e) {
                into[names[i]] = undefined;
            }
        }
        return into;
    }

    // The numbers of an enumeration differ between versions, its names do not.
    function named(all, names, value) {
        names = names.split(" ");
        for (var i = 0; i < names.length; i++) {
            if (all[names[i]] !== undefined && all[names[i]] === value) {
                return names[i];
            }
        }
        return String(value);
    }

    function valueOf(kind, v) {
        if (kind === "SHAPE") {
            var shape = some(v, "closed vertices inTangents outTangents", {});
            if (v.featherRadii && v.featherRadii.length) {
                some(v, "featherRadii featherSegLocs featherRelSegLocs", shape);
            }
            return shape;
        }
        if (kind === "MARKER") {
            return some(v, "comment duration label chapter url cuePointName", {});
        }
        if (kind === "TEXT_DOCUMENT") {
            return some(v, "text", {});
        }
        return v;
    }

    function eases(all) {
        var out = [];
        for (var i = 0; i < all.length; i++) {
            out.push([all[i].speed, all[i].influence]);
        }
        return out;
    }

    function keyframe(p, kind, i) {
        var ways = "LINEAR BEZIER HOLD";
        var k = {time: p.keyTime(i), value: valueOf(kind, p.keyValue(i))};
        if (kind === "MARKER") {
            return k;
        }
        k.incoming = named(KeyframeInterpolationType, ways, p.keyInInterpolationType(i));
        k.outgoing = named(KeyframeInterpolationType, ways, p.keyOutInterpolationType(i));
        if (k.incoming === "BEZIER") {
            k.easeIn = eases(p.keyInTemporalEase(i));
        }
        if (k.outgoing === "BEZIER") {
            k.easeOut = eases(p.keyOutTemporalEase(i));
        }
        k.continuous = p.keyTemporalContinuous(i);
        if (kind === "TwoD_SPATIAL" || kind === "ThreeD_SPATIAL") {
            k.tangentIn = p.keyInSpatialTangent(i);
            k.tangentOut = p.keyOutSpatialTangent(i);
            k.roving = p.keyRoving(i);
        }
        return k;
    }

    // What After Effects makes of the keyframes a third of the way through the first, the middle
    // and the last gap between them. The reader compares it with what comes out there.
    function seen(p, kind) {
        var gaps = p.numKeys - 1;
        var at = [1, Math.ceil(gaps / 2), gaps];
        var out = [];
        for (var i = 0; i < at.length && gaps > 0; i++) {
            if (i === 0 || at[i] !== at[i - 1]) {
                var from = p.keyTime(at[i]);
                var t = from + (p.keyTime(at[i] + 1) - from) / 3;
                out.push([t, valueOf(kind, p.valueAtTime(t, true))]);
            }
        }
        return out;
    }

    function property(p, out) {
        var kind = named(PropertyValueType, KINDS, p.propertyValueType);
        out.kind = kind;
        if (kind === "NO_VALUE" || kind === "CUSTOM_VALUE") {
            return out;
        }
        if (p.matchName === "ADBE Position" && p.dimensionsSeparated) {
            out.separated = true;
            return out;
        }
        if (p.canSetExpression && p.expression) {
            out.expression = p.expression;
            out.expressionEnabled = p.expressionEnabled;
        }
        if (p.numKeys > 0) {
            out.keys = [];
            for (var i = 1; i <= p.numKeys; i++) {
                out.keys.push(keyframe(p, kind, i));
            }
            if (kind !== "MARKER" && kind !== "TEXT_DOCUMENT") {
                out.seen = seen(p, kind);
            }
        } else if (kind !== "MARKER") {
            // The value without the expression.
            out.value = valueOf(kind, out.expressionEnabled ? p.valueAtTime(0, true) : p.value);
        }
        return out;
    }

    function mask(p) {
        var out = some(p, "inverted locked", {});
        out.mode = named(MaskMode, "NONE ADD SUBTRACT INTERSECT LIGHTEN DARKEN DIFFERENCE", p.maskMode);
        out.falloff = named(MaskFeatherFalloff, "FFO_LINEAR FFO_SMOOTH", p.maskFeatherFalloff);
        out.motionBlur = named(MaskMotionBlur, "SAME_AS_LAYER ON OFF", p.maskMotionBlur);
        return out;
    }

    // A property, or a group with all that is in it.
    function node(p) {
        var out = {match: p.matchName, name: p.name, changed: p.isModified};
        try {
            if (p.propertyType === PropertyType.PROPERTY) {
                return property(p, out);
            }
            if (p.canSetEnabled && !p.enabled) {
                out.off = true;
            }
            if (p.isMask) {
                out.mask = mask(p);
            }
            out.of = [];
            for (var i = 1; i <= p.numProperties; i++) {
                out.of.push(node(p.property(i)));
            }
            return out;
        } catch (e) {
            return {match: out.match, name: out.name, changed: true, error: String(e)};
        }
    }

    function layer(comp, l) {
        var out = some(l, "index name matchName hasVideo enabled audioEnabled solo shy locked label comment " +
            "inPoint outPoint startTime stretch nullLayer adjustmentLayer threeDLayer motionBlur " +
            "collapseTransformation guideLayer effectsActive preserveTransparency timeRemapEnabled",
            {comp: comp.id});
        out.autoOrient = named(AutoOrientType, "NO_AUTO_ORIENT ALONG_PATH CAMERA_OR_POINT_OF_INTEREST " +
            "CHARACTERS_TOWARD_CAMERA", l.autoOrient);
        if (l.parent) {
            out.parent = l.parent.index;
        }
        if (l.matchName === "ADBE Light Layer") {
            out.lightType = named(LightType, "PARALLEL SPOT POINT AMBIENT ENVIRONMENT", l.lightType);
        } else if (l.matchName !== "ADBE Camera Layer") {
            out.blendingMode = named(BlendingMode, BLENDING, l.blendingMode);
            out.frameBlending = named(FrameBlendingType, "NO_FRAME_BLEND FRAME_MIX PIXEL_MOTION",
                l.frameBlendingType);
            out.quality = named(LayerQuality, "BEST DRAFT WIREFRAME", l.quality);
            if (l.source) {
                out.source = l.source.id;
            }
            if (l.hasTrackMatte) {
                // Before version 23 the matte was always the layer above.
                out.matte = {
                    layer: l.trackMatteLayer ? l.trackMatteLayer.index : l.index - 1,
                    type: named(TrackMatteType, "ALPHA ALPHA_INVERTED LUMA LUMA_INVERTED", l.trackMatteType)
                };
            }
        }
        if (l.marker && l.marker.numKeys > 0) {
            out.marker = node(l.marker);
        }
        out.of = [];
        var known = {"ADBE Marker": true, "ADBE Time Remapping": true};
        function add(names, always) {
            for (var i = 0; i < names.length; i++) {
                known[names[i]] = true;
                var p = null;
                try {
                    p = l.property(names[i]);
                } catch (e) {
                    // This kind of layer does not have it.
                }
                if (p && (always || p.isModified)) {
                    out.of.push(node(p));
                }
            }
        }
        add(WHOLE, true);
        add(CHANGED, false);
        if (out.timeRemapEnabled) {
            add(["ADBE Time Remapping"], true);
        }
        // What a newer version may have besides.
        for (var i = 1; i <= l.numProperties; i++) {
            var p = l.property(i);
            if (p && !known[p.matchName] && p.isModified) {
                out.of.push(node(p));
            }
        }
        return out;
    }

    function comp(c, out) {
        some(c, "width height pixelAspect frameDuration duration displayStartTime bgColor motionBlur " +
            "shutterAngle shutterPhase motionBlurSamplesPerFrame workAreaStart workAreaDuration " +
            "frameBlending preserveNestedFrameRate useProxy numLayers", out);
        if (c.markerProperty && c.markerProperty.numKeys > 0) {
            out.marker = node(c.markerProperty);
        }
        out.guides = [];
        for (var i = 0; c.guides && i < c.guides.length; i++) {
            var g = c.guides[i];
            // The numbers changed when these names came, in version 26.5.
            var names = typeof GuideOrientationType !== "undefined";
            out.guides.push({
                vertical: g.orientationType === (names ? GuideOrientationType.VERTICAL : 1),
                percent: names && g.positionType === GuidePositionType.PERCENTAGE,
                fromEnd: g.pinned === true,
                position: g.position
            });
        }
        return out;
    }

    function pathOf(source) {
        if (source instanceof FileSource) {
            return source.missingFootagePath || source.file.fsName;
        }
        return undefined;
    }

    function footage(f, out) {
        var s = f.mainSource;
        some(f, "width height pixelAspect duration frameRate hasVideo hasAudio useProxy", out);
        if (s instanceof SolidSource) {
            out.color = s.color;
            return out;
        }
        out.file = pathOf(s);
        if (f.proxySource) {
            out.proxy = pathOf(f.proxySource);
        }
        some(s, "isStill hasAlpha invertAlpha premulColor conformFrameRate loop", out);
        out.alphaMode = named(AlphaMode, "IGNORE STRAIGHT PREMULTIPLIED", s.alphaMode);
        if (!s.isStill) {
            out.fields = named(FieldSeparationType, "OFF UPPER_FIELD_FIRST LOWER_FIELD_FIRST",
                s.fieldSeparationType);
            out.pulldown = named(PulldownPhase.RemovePulldown || PulldownPhase, PULLDOWN, s.removePulldown);
        }
        return out;
    }

    // ---- Writing ----

    function say(english, russian) {
        return String(app.isoLanguage).indexOf("ru") === 0 ? russian : english;
    }

    // What tells that the project is still the same one, and as it was.
    function state() {
        var p = app.project;
        return [p.revision, p.numItems, p.file ? p.file.fsName : ""].join("\n");
    }

    var file;
    var before;
    var palette;
    var bar;
    var stopped = false;
    var items = 0;
    var layers = 0;
    // The composition whose layers are written, and which of them was the last.
    var open = null;
    var last = 0;

    function write(what, value) {
        var line = {};
        line[what] = value;
        if (!file.write(json(line) + "\n")) {
            throw new Error(file.error || say("The disk is full.", "На диске нет места."));
        }
    }

    // One thing that cannot be read does not keep the others from being written. Says if it
    // could be.
    function attempt(what, at, read) {
        var value;
        try {
            value = read();
        } catch (e) {
            write("failed", {at: at, why: String(e)});
            return false;
        }
        write(what, value);
        return true;
    }

    // Writes the next item or layer. False if there is none.
    function next() {
        if (open) {
            if (last < open.numLayers) {
                last++;
                layers++;
                attempt("layer", open.name + " / " + last, function () {
                    return layer(open, open.layer(last));
                });
                return true;
            }
            open = null;
        }
        if (items === app.project.numItems) {
            return false;
        }
        items++;
        var it = app.project.item(items);
        var out = some(it, "id name comment", {});
        if (it.parentFolder && it.parentFolder.id !== app.project.rootFolder.id) {
            out.parent = it.parentFolder.id;
        }
        if (it instanceof FolderItem) {
            write("folder", out);
        } else if (it instanceof CompItem) {
            var read = attempt("comp", it.name, function () {
                return comp(it, out);
            });
            open = read ? it : null;
            last = 0;
        } else {
            attempt("footage", it.name, function () {
                return footage(it, out);
            });
        }
        return true;
    }

    function end(said) {
        palette.onClose = null;
        palette.close();
        file.close();
        if (said !== null) {
            file.remove();
            alert(said);
        }
        $.global.mishExport = undefined;
    }

    function turn() {
        try {
            if (stopped) {
                end(say("Stopped. Nothing was written.", "Остановлено. Файл не записан."));
                return;
            }
            if (state() !== before) {
                end(say("The project was changed in the meantime. Nothing was written: run the script again.",
                    "Проект за это время изменился. Файл не записан: запустите скрипт ещё раз."));
                return;
            }
            var until = new Date().getTime() + TURN;
            do {
                if (!next()) {
                    write("end", {items: items, layers: layers});
                    end(null);
                    alert(say("Written: ", "Записано: ") + file.fsName + "\n" +
                        say("Import this file in MISH Effects.", "Импортируйте этот файл в MISH Effects."));
                    return;
                }
            } while (new Date().getTime() < until);
            bar.value = items;
            app.scheduleTask("$.global.mishExport.turn()", 10, false);
        } catch (e) {
            end(String(e));
        }
    }

    function start() {
        var p = app.project;
        if (!p || p.numItems === 0) {
            alert(say("Open a project first.", "Сначала откройте проект."));
            return;
        }
        var name = p.file ? File.decode(p.file.name).replace(/\.aepx?$/i, "") : "project";
        var folder = p.file ? p.file.parent : Folder.desktop;
        file = new File(folder.fsName + "/" + name + ".mishx");
        file = file.saveDlg(say("Write the project for MISH Effects", "Записать проект для MISH Effects"));
        if (!file) {
            return;
        }
        if (!/\.mishx$/i.test(file.name)) {
            file = new File(file.fsName + ".mishx");
        }
        file.encoding = "UTF-8";
        file.lineFeed = "Unix";
        if (!file.open("w")) {
            alert(say("The file cannot be written. Allow it in Settings > Scripting & Expressions: " +
                "Allow Scripts to Write Files and Access Network.",
                "Файл не записывается. Разрешите это в настройках, раздел Scripting & Expressions: " +
                "Allow Scripts to Write Files and Access Network."));
            return;
        }
        before = state();
        palette = new Window("palette", "MISH Effects");
        bar = palette.add("progressbar", undefined, 0, p.numItems);
        bar.preferredSize = [320, 8];
        palette.add("button", undefined, say("Cancel", "Отмена")).onClick = function () {
            stopped = true;
        };
        palette.onClose = function () {
            stopped = true;
        };
        palette.show();
        write("mishx", {
            format: FORMAT,
            version: app.version,
            language: app.isoLanguage,
            name: name,
            folder: p.file ? p.file.parent.fsName : "",
            bitsPerChannel: p.bitsPerChannel,
            linearBlending: p.linearBlending,
            workingSpace: p.workingSpace
        });
        turn();
    }

    return {start: start, turn: turn};
})();

$.global.mishExport.start();
