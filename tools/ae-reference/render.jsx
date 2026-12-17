// SPDX-License-Identifier: GPL-3.0-only
// MISH Effects fidelity corpus: builds the scenes of scenes.json in After Effects through
// its scripting API and renders each one to an OpenEXR file.
//
// Run in After Effects: File > Scripts > Run Script File..., pick this file. It asks for
// scenes.json (next to this script by default) and for an empty output folder, creates a
// new project, renders, and saves the project next to the renders for reference.
// Instructions: docs/FIDELITY.md. Written for After Effects 2023 (23.0) or newer.

(function () {
    var MODE_NAMES = {
        silhouette_luma: ["SILHOUETTE_LUMA", "SILHOUETE_LUMA"]
    };

    function blendingMode(name) {
        var candidates = MODE_NAMES[name] || [name.toUpperCase()];
        for (var i = 0; i < candidates.length; i++) {
            if (BlendingMode[candidates[i]] !== undefined) {
                return BlendingMode[candidates[i]];
            }
        }
        throw new Error("After Effects has no blending mode " + name);
    }

    function matteType(name) {
        var map = {
            alpha: TrackMatteType.ALPHA,
            alpha_inverted: TrackMatteType.ALPHA_INVERTED,
            luma: TrackMatteType.LUMA,
            luma_inverted: TrackMatteType.LUMA_INVERTED
        };
        return map[name];
    }

    function readJson(file) {
        file.encoding = "UTF-8";
        if (!file.open("r")) {
            throw new Error("cannot open " + file.fsName);
        }
        var text = file.read();
        file.close();
        // ExtendScript has no JSON object; the file is our own data, written by
        // make_scenes.py, and is evaluated as an object literal.
        return eval("(" + text + ")");
    }

    function frameTime(scene, frame) {
        return frame / scene.fps;
    }

    function addLayer(comp, spec, comps, scene) {
        var layer;
        if (spec.solid) {
            var c = spec.solid.color;
            layer = comp.layers.addSolid([c[0], c[1], c[2]], spec.name, spec.solid.size[0], spec.solid.size[1], 1.0);
        } else {
            layer = comp.layers.add(comps[spec.comp]);
            layer.name = spec.name;
        }
        var t = layer.property("ADBE Transform Group");
        if (spec.anchor) {
            t.property("ADBE Anchor Point").setValue([spec.anchor[0], spec.anchor[1]]);
        }
        if (spec.position) {
            t.property("ADBE Position").setValue([spec.position[0], spec.position[1]]);
        }
        if (spec.scale) {
            t.property("ADBE Scale").setValue([spec.scale[0], spec.scale[1]]);
        }
        if (spec.rotation !== undefined) {
            t.property("ADBE Rotate Z").setValue(spec.rotation);
        }
        if (spec.opacity !== undefined) {
            t.property("ADBE Opacity").setValue(spec.opacity);
        }
        if (spec.keys) {
            var names = { position: "ADBE Position", rotation: "ADBE Rotate Z", opacity: "ADBE Opacity" };
            for (var k in spec.keys) {
                var prop = t.property(names[k]);
                var keys = spec.keys[k];
                for (var i = 0; i < keys.length; i++) {
                    prop.setValueAtTime(frameTime(scene, keys[i][0]), keys[i][1]);
                }
                for (var j = 1; j <= prop.numKeys; j++) {
                    prop.setInterpolationTypeAtKey(j, KeyframeInterpolationType.LINEAR, KeyframeInterpolationType.LINEAR);
                }
            }
        }
        if (spec.mode) {
            layer.blendingMode = blendingMode(spec.mode);
        }
        if (spec.preserve) {
            layer.preserveTransparency = true;
        }
        if (spec.adjustment) {
            layer.adjustmentLayer = true;
        }
        if (spec.collapse) {
            layer.collapseTransformation = true;
        }
        if (spec.motion_blur) {
            layer.motionBlur = true;
        }
        if (spec.enabled === false) {
            layer.enabled = false;
        }
        return layer;
    }

    function buildComp(name, width, height, layers, scene, comps, folder) {
        var duration = Math.max(2, (scene.frame + 2)) / scene.fps;
        var comp = app.project.items.addComp(name, width, height, 1.0, duration, scene.fps);
        comp.parentFolder = folder;
        comp.bgColor = [0, 0, 0];
        var made = {};
        // Bottom first: each new layer goes on top.
        for (var i = 0; i < layers.length; i++) {
            made[layers[i].name] = addLayer(comp, layers[i], comps, scene);
        }
        for (var j = 0; j < layers.length; j++) {
            var spec = layers[j];
            if (spec.matte) {
                made[spec.name].setTrackMatte(made[spec.matte.layer], matteType(spec.matte.mode));
                // setTrackMatte may switch the matte layer off; keep what the scene says.
                made[spec.matte.layer].enabled = findLayer(layers, spec.matte.layer).enabled !== false;
            }
        }
        if (scene.motion_blur) {
            comp.motionBlur = true;
            comp.shutterAngle = scene.motion_blur.angle;
            comp.shutterPhase = scene.motion_blur.phase;
            comp.motionBlurSamplesPerFrame = scene.motion_blur.samples;
            comp.motionBlurAdaptiveSampleLimit = scene.motion_blur.samples;
        }
        return comp;
    }

    function findLayer(layers, name) {
        for (var i = 0; i < layers.length; i++) {
            if (layers[i].name === name) {
                return layers[i];
            }
        }
        return {};
    }

    function configureOutput(om, file) {
        om.file = file;
        // setSettings exists from After Effects 23.0. Without it the user picks an
        // OpenEXR template by hand (docs/FIDELITY.md).
        if (om.setSettings) {
            om.setSettings({
                "Format": "OpenEXR",
                "Channels": "RGB + Alpha",
                "Color": "Premultiplied (Matted)",
                "Depth": "Floating Point"
            });
        }
    }

    var here = new File($.fileName).parent;
    var scenesFile = File.openDialog("scenes.json of MISH Effects", "*.json");
    if (!scenesFile) {
        scenesFile = new File(here.fsName + "/scenes.json");
    }
    var data = readJson(scenesFile);
    var outFolder = Folder.selectDialog("Empty folder for the EXR renders");
    if (!outFolder) {
        return;
    }

    app.newProject();
    // Unmanaged color: working values go to the EXR files unchanged.
    try {
        app.project.workingSpace = "None";
    } catch (e) {
        app.project.workingSpace = "";
    }
    var folder = app.project.items.addFolder("MISH fidelity");

    // Group scenes by bit depth and gamma: both are project settings in After Effects.
    var groups = {};
    var order = [];
    for (var s = 0; s < data.scenes.length; s++) {
        var sc = data.scenes[s];
        var key = sc.bpc + (sc.linear ? "-linear" : "-video");
        if (!groups[key]) {
            groups[key] = [];
            order.push(key);
        }
        groups[key].push(sc);
    }

    for (var g = 0; g < order.length; g++) {
        var list = groups[order[g]];
        app.project.bitsPerChannel = list[0].bpc;
        app.project.linearBlending = list[0].linear;
        var rq = app.project.renderQueue;
        while (rq.numItems > 0) {
            rq.item(1).remove();
        }
        for (var i = 0; i < list.length; i++) {
            var scene = list[i];
            var comps = {};
            for (var c = 0; c < scene.comps.length; c++) {
                var cs = scene.comps[c];
                comps[cs.name] = buildComp(scene.name + " / " + cs.name, cs.width, cs.height, cs.layers, scene, comps, folder);
            }
            var main = buildComp(scene.name, scene.width, scene.height, scene.layers, scene, comps, folder);
            var item = rq.items.add(main);
            item.timeSpanStart = frameTime(scene, scene.frame);
            item.timeSpanDuration = 1 / scene.fps;
            configureOutput(item.outputModule(1), new File(outFolder.fsName + "/" + scene.name + "_[#####].exr"));
        }
        rq.render();
    }

    app.project.save(new File(outFolder.fsName + "/mish-fidelity.aep"));
    alert("MISH fidelity: rendered " + data.scenes.length + " scenes to " + outFolder.fsName);
})();
