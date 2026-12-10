/*
 * Frida font probe for the original Fiesta clients (32-bit).
 *
 * Hooks the GDI/USER32/D3DX font APIs and sends one JSON object per event.
 * Use with tools/research/font_probe.py, or:
 *
 *   frida -f "C:\...\Fiesta.bin" -l tools/research/font_probe.js --runtime=v8
 *
 * The script is read-only: it observes arguments and sends them to the host.
 */

var SEND = true;

function logEvent(obj) {
    obj.time = Date.now();
    if (SEND) {
        send(obj);
    }
    console.log(JSON.stringify(obj));
}

function resolve(moduleName, exportName) {
    try {
        if (typeof Module.findExportByName === "function") {
            return Module.findExportByName(moduleName, exportName);
        }
        return Module.getExportByName(moduleName, exportName);
    } catch (e) {
        return null;
    }
}

function readAnsi(ptr, max) {
    if (ptr.isNull()) return null;
    try {
        return ptr.readUtf8String(max || 256);
    } catch (e) {
        return null;
    }
}

function readWide(ptr, max) {
    if (ptr.isNull()) return null;
    try {
        return ptr.readUtf16String(max || 256);
    } catch (e) {
        return null;
    }
}

function parseLogfont(ptr) {
    return {
        height: ptr.add(0).readS32(),
        width: ptr.add(4).readS32(),
        weight: ptr.add(16).readS32(),
        italic: ptr.add(20).readU8(),
        underline: ptr.add(21).readU8(),
        strikeout: ptr.add(22).readU8(),
        charset: ptr.add(23).readU8(),
        quality: ptr.add(26).readU8(),
        pitch: ptr.add(27).readU8(),
        face: readAnsi(ptr.add(28), 64)
    };
}

function hook(moduleName, exportName, handler) {
    var addr = resolve(moduleName, exportName);
    if (addr === null) {
        return false;
    }
    try {
        Interceptor.attach(addr, handler);
        return true;
    } catch (e) {
        return false;
    }
}

function callerOf(ctx) {
    try {
        return ctx.returnAddress.toString();
    } catch (e) {
        return null;
    }
}

function main() {
    if (Process.arch !== "ia32") {
        console.log("font_probe: expected a 32-bit process, got " + Process.arch);
    }

    var hooked = [];

    if (hook("gdi32.dll", "CreateFontA", {
        onEnter: function (args) {
            logEvent({
                api: "CreateFontA",
                height: args[0].toInt32(),
                width: args[1].toInt32(),
                weight: args[4].toInt32(),
                italic: args[5].toInt32(),
                underline: args[6].toInt32(),
                strikeout: args[7].toInt32(),
                charset: args[8].toInt32(),
                quality: args[11].toInt32(),
                pitch: args[12].toInt32(),
                face: readAnsi(args[13], 64),
                caller: callerOf(this)
            });
        }
    })) hooked.push("CreateFontA");

    if (hook("gdi32.dll", "CreateFontIndirectA", {
        onEnter: function (args) {
            var lf = parseLogfont(args[0]);
            lf.api = "CreateFontIndirectA";
            lf.caller = callerOf(this);
            logEvent(lf);
        }
    })) hooked.push("CreateFontIndirectA");

    if (hook("gdi32.dll", "AddFontResourceA", {
        onEnter: function (args) {
            logEvent({
                api: "AddFontResourceA",
                path: readAnsi(args[0], 260),
                caller: callerOf(this)
            });
        }
    })) hooked.push("AddFontResourceA");

    var GetCurrentObject = resolve("gdi32.dll", "GetCurrentObject");
    var GetObjectA = resolve("gdi32.dll", "GetObjectA");
    var currentFont = null;
    if (GetCurrentObject !== null && GetObjectA !== null) {
        var getCurrentObject = new NativeFunction(GetCurrentObject, "pointer", ["pointer", "uint"]);
        var getObjectA = new NativeFunction(GetObjectA, "int", ["pointer", "int", "pointer"]);
        currentFont = function (hdc) {
            try {
                var hfont = getCurrentObject(hdc, 6 /* OBJ_FONT */);
                if (hfont.isNull()) return null;
                var buf = Memory.alloc(60);
                if (getObjectA(hfont, 60, buf) === 0) return null;
                return parseLogfont(buf);
            } catch (e) {
                return null;
            }
        };
    }

    if (hook("user32.dll", "DrawTextA", {
        onEnter: function (args) {
            var count = args[2].toInt32();
            var text = count < 0 ? readAnsi(args[1], 240) : readAnsi(args[1], Math.min(count, 240));
            logEvent({
                api: "DrawTextA",
                text: text,
                flags: args[4].toInt32(),
                font: currentFont ? currentFont(args[0]) : null,
                caller: callerOf(this)
            });
        }
    })) hooked.push("DrawTextA");

    if (hook("user32.dll", "DrawTextW", {
        onEnter: function (args) {
            var count = args[2].toInt32();
            var text = count < 0 ? readWide(args[1], 240) : readWide(args[1], Math.min(count, 240));
            logEvent({
                api: "DrawTextW",
                text: text,
                flags: args[4].toInt32(),
                font: currentFont ? currentFont(args[0]) : null,
                caller: callerOf(this)
            });
        }
    })) hooked.push("DrawTextW");

    if (hook("user32.dll", "TextOutA", {
        onEnter: function (args) {
            var count = args[2].toInt32();
            logEvent({
                api: "TextOutA",
                text: count < 0 ? readAnsi(args[1], 240) : readAnsi(args[1], Math.min(count, 240)),
                font: currentFont ? currentFont(args[0]) : null,
                caller: callerOf(this)
            });
        }
    })) hooked.push("TextOutA");

    if (hook("user32.dll", "TextOutW", {
        onEnter: function (args) {
            var count = args[2].toInt32();
            logEvent({
                api: "TextOutW",
                text: count < 0 ? readWide(args[1], 240) : readWide(args[1], Math.min(count, 240)),
                font: currentFont ? currentFont(args[0]) : null,
                caller: callerOf(this)
            });
        }
    })) hooked.push("TextOutW");

    // The client has a custom PgFont/CSpFont renderer. It uses the GDI font as
    // the glyph source but does not call DrawText/TextOut in the static image.
    // GetTextExtentPoint is the text-run anchor of that renderer.
    if (hook("gdi32.dll", "GetTextExtentPointA", {
        onEnter: function (args) {
            var count = args[2].toInt32();
            logEvent({
                api: "GetTextExtentPointA",
                text: count < 0 ? readAnsi(args[1], 240) : readAnsi(args[1], Math.min(count, 240)),
                font: currentFont ? currentFont(args[0]) : null,
                caller: callerOf(this)
            });
        }
    })) hooked.push("GetTextExtentPointA");

    if (hook("gdi32.dll", "GetTextExtentPoint32A", {
        onEnter: function (args) {
            var count = args[2].toInt32();
            logEvent({
                api: "GetTextExtentPoint32A",
                text: count < 0 ? readAnsi(args[1], 240) : readAnsi(args[1], Math.min(count, 240)),
                font: currentFont ? currentFont(args[0]) : null,
                caller: callerOf(this)
            });
        }
    })) hooked.push("GetTextExtentPoint32A");

    if (hook("gdi32.dll", "GetTextExtentPointW", {
        onEnter: function (args) {
            var count = args[2].toInt32();
            logEvent({
                api: "GetTextExtentPointW",
                text: count < 0 ? readWide(args[1], 240) : readWide(args[1], Math.min(count, 240)),
                font: currentFont ? currentFont(args[0]) : null,
                caller: callerOf(this)
            });
        }
    })) hooked.push("GetTextExtentPointW");

    if (hook("gdi32.dll", "GetTextExtentPoint32W", {
        onEnter: function (args) {
            var count = args[2].toInt32();
            logEvent({
                api: "GetTextExtentPoint32W",
                text: count < 0 ? readWide(args[1], 240) : readWide(args[1], Math.min(count, 240)),
                font: currentFont ? currentFont(args[0]) : null,
                caller: callerOf(this)
            });
        }
    })) hooked.push("GetTextExtentPoint32W");

    // D3DX9 can be any d3dx9_XX.dll. Hook the first one that is loaded.
    var modules = Process.enumerateModules();
    for (var i = 0; i < modules.length; i++) {
        var name = modules[i].name.toLowerCase();
        if (name.indexOf("d3dx9") !== 0) continue;
        if (hook(modules[i].name, "D3DXCreateFontA", {
            onEnter: function (args) {
                logEvent({
                    api: "D3DXCreateFontA",
                    height: args[1].toInt32(),
                    width: args[2].toInt32(),
                    weight: args[3].toInt32(),
                    italic: args[5].toInt32(),
                    charset: args[6].toInt32(),
                    quality: args[8].toInt32(),
                    face: readAnsi(args[10], 64),
                    caller: callerOf(this)
                });
            }
        })) hooked.push(modules[i].name + "!D3DXCreateFontA");
        break;
    }

    logEvent({
        api: "probe-ready",
        arch: Process.arch,
        hooked: hooked
    });
}

main();
