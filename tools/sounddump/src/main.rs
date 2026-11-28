//! Inspect `ressound` containers, the `miles` providers and the authored SHN
//! sound references. Read-only; nothing is renamed or repaired.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use fiesta_audio::{
    BgmRefState, MilesProviderKind, SoundContainer, SoundIndex, SoundKind, SoundRefState,
    load_ambience, load_bgm, load_damage, parse_miles_pe, parse_mp3, parse_wav, plan_ambience,
    plan_bgm, plan_damage, scan_miles, scan_ressound,
};
use fiesta_shn::parse_shn;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
        return ExitCode::from(2);
    }
    match args[0].as_str() {
        "-h" | "--help" => {
            usage();
            ExitCode::SUCCESS
        }
        "--sweep" => match args.get(1) {
            Some(dir) => sweep(Path::new(dir)),
            None => {
                usage();
                ExitCode::from(2)
            }
        },
        "--refs" => match args.get(1) {
            Some(dir) => refs(Path::new(dir)),
            None => {
                usage();
                ExitCode::from(2)
            }
        },
        "--ambience" => match args.get(1) {
            Some(dir) => ambience(Path::new(dir)),
            None => {
                usage();
                ExitCode::from(2)
            }
        },
        "--bgm" => match args.get(1) {
            Some(dir) => bgm(Path::new(dir)),
            None => {
                usage();
                ExitCode::from(2)
            }
        },
        "--damage" => match args.get(1) {
            Some(dir) => damage(Path::new(dir)),
            None => {
                usage();
                ExitCode::from(2)
            }
        },
        path => dump(Path::new(path)),
    }
}

fn usage() {
    eprintln!("sounddump 0.1.0");
    eprintln!("  sounddump <file.wav|file.mp3|file.m3d|file.asi|file.flt>");
    eprintln!("  sounddump --sweep <client>   ressound + miles inventory and codecs");
    eprintln!("  sounddump --refs <client>    resolve SHN sound references");
    eprintln!("  sounddump --ambience <client> AmbienceSound rows, zones and resolutions");
    eprintln!("  sounddump --bgm <client>     MapViewInfo BGM playlists and resolutions");
    eprintln!("  sounddump --damage <client>  DamageSoundInfo matrix and resolutions");
}

fn kind_label(kind: SoundKind) -> &'static str {
    match kind {
        SoundKind::Wav => "wav",
        SoundKind::Mp3 => "mp3",
        SoundKind::Miles(MilesProviderKind::M3d) => "m3d",
        SoundKind::Miles(MilesProviderKind::Asi) => "asi",
        SoundKind::Miles(MilesProviderKind::Flt) => "flt",
        SoundKind::Foreign => "foreign",
    }
}

fn version_label(version: fiesta_audio::MpegVersion) -> &'static str {
    match version {
        fiesta_audio::MpegVersion::V1 => "MPEG-1",
        fiesta_audio::MpegVersion::V2 => "MPEG-2",
        fiesta_audio::MpegVersion::V25 => "MPEG-2.5",
    }
}

fn layer_label(layer: fiesta_audio::MpegLayer) -> &'static str {
    match layer {
        fiesta_audio::MpegLayer::Layer1 => "Layer I",
        fiesta_audio::MpegLayer::Layer2 => "Layer II",
        fiesta_audio::MpegLayer::Layer3 => "Layer III",
    }
}

fn chunk_id(id: &[u8; 4]) -> String {
    id.iter()
        .map(|&byte| {
            if (0x20..=0x7E).contains(&byte) {
                byte as char
            } else {
                '.'
            }
        })
        .collect()
}

fn dump(path: &Path) -> ExitCode {
    let data = match std::fs::read(path) {
        Ok(data) => data,
        Err(err) => {
            eprintln!("read {}: {err}", path.display());
            return ExitCode::from(3);
        }
    };
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match extension.as_str() {
        "wav" => match parse_wav(&data) {
            Ok(wav) => {
                println!("file          {}", path.display());
                println!("container     RIFF/WAVE");
                println!("kind          {}", kind_label(wav.kind()));
                println!("codec         {}", wav.codec());
                println!("format tag    0x{:04X}", wav.format.format_tag);
                println!("channels      {}", wav.format.channels);
                println!("sample rate   {}", wav.format.sample_rate);
                println!("bits          {}", wav.format.bits_per_sample);
                println!("avg bytes/sec {}", wav.format.avg_bytes_per_sec);
                println!("block align   {}", wav.format.block_align);
                println!("cb size       {}", wav.format.cb_size);
                println!(
                    "samples/block {}",
                    wav.format
                        .samples_per_block
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "-".to_string())
                );
                println!(
                    "fact samples  {}",
                    wav.fact_samples
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "-".to_string())
                );
                println!(
                    "data bytes    {}",
                    wav.data_chunk().map(|chunk| chunk.size).unwrap_or(0)
                );
                println!("empty         {}", wav.is_empty());
                println!("chunks        {}", wav.chunks.len());
                for chunk in &wav.chunks {
                    println!(
                        "  {:<4} {} @{}",
                        chunk_id(&chunk.id),
                        chunk.size,
                        chunk.body.start
                    );
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("parse {}: {err}", path.display());
                ExitCode::from(3)
            }
        },
        "mp3" => match parse_mp3(&data) {
            Ok(mp3) => {
                println!("file          {}", path.display());
                println!("container     MPEG audio");
                println!("kind          {}", kind_label(mp3.kind()));
                println!("codec         {}", mp3.codec());
                match &mp3.id3 {
                    Some(tag) => println!(
                        "id3           v2.{}.{} flags=0x{:02X} size={}",
                        tag.version.0, tag.version.1, tag.flags, tag.size
                    ),
                    None => println!("id3           -"),
                }
                println!("first frame   {}", mp3.first_frame_at);
                if let Some(frame) = &mp3.first_frame {
                    println!("mpeg version  {}", version_label(frame.version));
                    println!("layer         {}", layer_label(frame.layer));
                    println!("bitrate kbps  {}", frame.bitrate_kbps);
                    println!("sample rate   {}", frame.sample_rate);
                    println!("channel mode  {}", frame.channel_mode);
                    println!("padding       {}", frame.padding);
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("parse {}: {err}", path.display());
                ExitCode::from(3)
            }
        },
        "m3d" | "asi" | "flt" => match parse_miles_pe(&data) {
            Ok(mut file) => {
                if let Some(kind) = MilesProviderKind::from_path(path) {
                    file.kind = kind;
                }
                println!("file          {}", path.display());
                println!("container     PE (Miles MSS RIB provider)");
                println!("kind          {}", kind_label(file.kind()));
                println!(
                    "exports       {}",
                    if file.exports.is_empty() {
                        "-".to_string()
                    } else {
                        file.exports.join(", ")
                    }
                );
                println!(
                    "services      {}",
                    if file.services.is_empty() {
                        "-".to_string()
                    } else {
                        file.services.join(", ")
                    }
                );
                println!(
                    "description   {}",
                    file.description.as_deref().unwrap_or("-")
                );
                if file.exports.iter().any(|export| export == "_RIB_Main@8") {
                    ExitCode::SUCCESS
                } else {
                    println!("warning       export _RIB_Main@8 missing");
                    ExitCode::from(3)
                }
            }
            Err(err) => {
                println!("file          {}", path.display());
                println!("kind          foreign");
                eprintln!("parse {}: {err}", path.display());
                ExitCode::from(3)
            }
        },
        other => {
            eprintln!("unsupported file type '{other}': {}", path.display());
            ExitCode::from(2)
        }
    }
}

fn sweep(client: &Path) -> ExitCode {
    let ressound = client.join("ressound");
    let miles = client.join("miles");
    if !ressound.is_dir() {
        eprintln!("ressound not found: {}", ressound.display());
        return ExitCode::from(5);
    }
    if !miles.is_dir() {
        eprintln!("miles not found: {}", miles.display());
        return ExitCode::from(5);
    }
    let report = match scan_ressound(&ressound) {
        Ok(report) => report,
        Err(err) => {
            eprintln!("scan {}: {err}", ressound.display());
            return ExitCode::from(3);
        }
    };
    let providers = match scan_miles(&miles) {
        Ok(report) => report,
        Err(err) => {
            eprintln!("scan {}: {err}", miles.display());
            return ExitCode::from(3);
        }
    };

    println!("ressound      {}", ressound.display());
    println!("files         {}", report.entries.len());
    println!("wav           {}", report.wav);
    println!("mp3           {}", report.mp3);
    println!("non-audio     {}", report.non_audio.len());
    for path in &report.non_audio {
        println!("  {}", path.display());
    }
    println!("empty data    {}", report.empty_data.len());
    for path in &report.empty_data {
        println!("  {}", path.display());
    }

    println!("signatures");
    for (signature, count) in &report.wav_signatures {
        println!(
            "  tag=0x{:04X} ch={} rate={} bits={} files={}",
            signature.format_tag,
            signature.channels,
            signature.sample_rate,
            signature.bits_per_sample,
            count
        );
    }

    let mut codecs: BTreeMap<String, usize> = BTreeMap::new();
    for entry in &report.entries {
        if entry.kind == SoundKind::Foreign {
            continue;
        }
        *codecs.entry(entry.codec.to_string()).or_insert(0) += 1;
    }
    println!("codecs");
    for (label, count) in codecs {
        println!("  {label:<10} {count}");
    }

    // The frame bitrate is not part of SoundEntry; recount the validated MP3
    // containers for the distribution required by M8.1 A3.
    let mut bitrates: BTreeMap<u32, usize> = BTreeMap::new();
    for entry in &report.entries {
        if entry.kind != SoundKind::Mp3 {
            continue;
        }
        let path = ressound.join(&entry.path);
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("warning: cannot re-read {}", path.display());
            continue;
        };
        match parse_mp3(&data) {
            Ok(mp3) => {
                if let Some(frame) = mp3.first_frame {
                    *bitrates.entry(frame.bitrate_kbps).or_insert(0) += 1;
                }
            }
            Err(err) => eprintln!("warning: {}: {err}", path.display()),
        }
    }
    println!("mp3 bitrates");
    for (kbps, count) in bitrates {
        println!("  {kbps:>3} kbps {count}");
    }

    println!("miles         {}", miles.display());
    println!("providers     {}", providers.files.len());
    let mut identified = true;
    for (path, provider) in &providers.files {
        let rib = provider
            .exports
            .iter()
            .any(|export| export == "_RIB_Main@8");
        if !rib {
            identified = false;
        }
        println!(
            "  {:<24} {:<4} exports={} description={}",
            path.display(),
            kind_label(SoundKind::Miles(provider.kind)),
            if provider.exports.is_empty() {
                "-".to_string()
            } else {
                provider.exports.join(",")
            },
            provider.description.as_deref().unwrap_or("-")
        );
        if !rib {
            println!("  warning: export _RIB_Main@8 missing");
        }
    }

    if identified {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(3)
    }
}

fn refs(client: &Path) -> ExitCode {
    let ressound = client.join("ressound");
    let ressystem = client.join("ressystem");
    if !ressound.is_dir() {
        eprintln!("ressound not found: {}", ressound.display());
        return ExitCode::from(5);
    }
    if !ressystem.is_dir() {
        eprintln!("ressystem not found: {}", ressystem.display());
        return ExitCode::from(5);
    }
    let index = match SoundIndex::build(&ressound) {
        Ok(index) => index,
        Err(err) => {
            eprintln!("index {}: {err}", ressound.display());
            return ExitCode::from(3);
        }
    };

    let mut unresolved: Vec<String> = Vec::new();

    let damage_path = ressystem.join("DamageSoundInfo.shn");
    let damage_data = match std::fs::read(&damage_path) {
        Ok(data) => data,
        Err(err) => {
            eprintln!("read {}: {err}", damage_path.display());
            return ExitCode::from(3);
        }
    };
    let damage = match parse_shn(&damage_data, "DamageSoundInfo") {
        Ok(table) => table,
        Err(err) => {
            eprintln!("parse {}: {err}", damage_path.display());
            return ExitCode::from(3);
        }
    };
    let mut damage_total = 0usize;
    let mut damage_resolved = 0usize;
    let mut damage_unresolved = 0usize;
    for row in &damage.rows {
        for value in &row.values {
            let Some(reference) = value.as_str() else {
                continue;
            };
            if reference.is_empty() || reference == "-" {
                continue;
            }
            damage_total += 1;
            if index.resolve(reference).is_some() {
                damage_resolved += 1;
            } else {
                damage_unresolved += 1;
                unresolved.push(format!("damage   {reference}"));
            }
        }
    }

    let ambience_dir = ressystem.join("AmbienceSound");
    let mut files: Vec<PathBuf> = match std::fs::read_dir(&ambience_dir) {
        Ok(entries) => entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .and_then(|extension| extension.to_str())
                    .map(|extension| extension.eq_ignore_ascii_case("shn"))
                    .unwrap_or(false)
            })
            .collect(),
        Err(err) => {
            eprintln!("read {}: {err}", ambience_dir.display());
            return ExitCode::from(3);
        }
    };
    files.sort();

    let mut tables = 0usize;
    let mut table_failures = 0usize;
    let mut ambience_total = 0usize;
    let mut ambience_exact = 0usize;
    let mut ambience_stem = 0usize;
    let mut ambience_unresolved = 0usize;
    for path in &files {
        let data = match std::fs::read(path) {
            Ok(data) => data,
            Err(err) => {
                eprintln!("read {}: {err}", path.display());
                table_failures += 1;
                continue;
            }
        };
        let table = match parse_shn(&data, "AmbienceSound") {
            Ok(table) => table,
            Err(err) => {
                eprintln!("parse {}: {err}", path.display());
                table_failures += 1;
                continue;
            }
        };
        tables += 1;
        let table_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("table");
        for row in 0..table.rows.len() {
            for column in ["acFileName1", "acFileName2", "acFileName3"] {
                let Some(value) = table.value(row, column) else {
                    continue;
                };
                let Some(reference) = value.as_str() else {
                    continue;
                };
                if reference.is_empty() || reference == "-" {
                    continue;
                }
                ambience_total += 1;
                if index.resolve(reference).is_some() {
                    if index.candidates(reference).is_empty() {
                        ambience_stem += 1;
                    } else {
                        ambience_exact += 1;
                    }
                } else {
                    ambience_unresolved += 1;
                    unresolved.push(format!("ambience {table_name} {reference}"));
                }
            }
        }
    }

    println!("ressound      {}", ressound.display());
    println!(
        "damage        refs={damage_total} resolved={damage_resolved} unresolved={damage_unresolved}"
    );
    println!(
        "ambience      tables={tables} refs={ambience_total} resolved={} unresolved={ambience_unresolved} (exact={ambience_exact} stem={ambience_stem})",
        ambience_exact + ambience_stem
    );
    println!("unresolved    {}", unresolved.len());
    for line in &unresolved {
        println!("  {line}");
    }
    if table_failures > 0 {
        ExitCode::from(3)
    } else {
        ExitCode::SUCCESS
    }
}

fn ref_label(state: SoundRefState) -> &'static str {
    match state {
        SoundRefState::Resolved => "exact",
        SoundRefState::ResolvedStem => "stem",
        SoundRefState::Unresolved => "unresolved",
        SoundRefState::Skipped => "skipped",
    }
}

fn bgm_label(state: BgmRefState) -> &'static str {
    match state {
        BgmRefState::Resolved => "exact",
        BgmRefState::ResolvedStem => "stem",
        BgmRefState::Unresolved => "unresolved",
        BgmRefState::Skipped => "skipped",
    }
}

fn bgm(client: &Path) -> ExitCode {
    let ressound = client.join("ressound");
    let ressystem = client.join("ressystem");
    let path = ressystem.join("MapViewInfo.shn");
    if !ressound.is_dir() {
        eprintln!("ressound not found: {}", ressound.display());
        return ExitCode::from(5);
    }
    if !path.is_file() {
        eprintln!("MapViewInfo not found: {}", path.display());
        return ExitCode::from(5);
    }
    let data = match std::fs::read(&path) {
        Ok(data) => data,
        Err(err) => {
            eprintln!("read {}: {err}", path.display());
            return ExitCode::from(3);
        }
    };
    let table = match parse_shn(&data, "MapViewInfo") {
        Ok(table) => table,
        Err(err) => {
            eprintln!("parse {}: {err}", path.display());
            return ExitCode::from(3);
        }
    };
    let index = match SoundIndex::build(&ressound) {
        Ok(index) => index,
        Err(err) => {
            eprintln!("index {}: {err}", ressound.display());
            return ExitCode::from(3);
        }
    };

    let mut maps = 0usize;
    let mut f1 = 0usize;
    let mut f2 = 0usize;
    let mut f3 = 0usize;
    let mut exact = 0usize;
    let mut stem = 0usize;
    let mut unresolved = 0usize;
    let mut delays: BTreeMap<u16, usize> = BTreeMap::new();
    let mut volumes: BTreeMap<u32, usize> = BTreeMap::new();
    let mut unresolved_names: BTreeMap<String, usize> = BTreeMap::new();
    let mut stem_refs: Vec<String> = Vec::new();
    let mut failures = 0usize;

    for row in 0..table.rows.len() {
        let Some(map_key) = table.value(row, "MapName").and_then(|value| value.as_str()) else {
            continue;
        };
        let playlist = match load_bgm(map_key, &table) {
            Ok(playlist) => playlist,
            Err(err) => {
                eprintln!("interpret {map_key}: {err}");
                failures += 1;
                continue;
            }
        };
        let tracks = plan_bgm(&playlist, &index);
        maps += 1;
        *delays.entry(playlist.delay_raw).or_insert(0) += 1;
        *volumes.entry(playlist.volume_raw).or_insert(0) += 1;
        if playlist.tracks[0].is_some() {
            f1 += 1;
        }
        if playlist.tracks[1].is_some() {
            f2 += 1;
        }
        if playlist.tracks[2].is_some() {
            f3 += 1;
        }
        let names: Vec<String> = tracks
            .iter()
            .map(|track| {
                if track.reference.is_empty() {
                    "-".to_string()
                } else {
                    track.reference.clone()
                }
            })
            .collect();
        let states: Vec<&str> = tracks.iter().map(|track| bgm_label(track.state)).collect();
        println!(
            "  {}: {}/{}/{} delay={} vol={} | resolve: {}",
            playlist.map_key,
            names[0],
            names[1],
            names[2],
            playlist.delay_raw,
            playlist.volume_raw,
            states.join(",")
        );
        for track in &tracks {
            match track.state {
                BgmRefState::Skipped => {}
                BgmRefState::Resolved => exact += 1,
                BgmRefState::ResolvedStem => {
                    stem += 1;
                    stem_refs.push(track.reference.clone());
                }
                BgmRefState::Unresolved => {
                    unresolved += 1;
                    *unresolved_names.entry(track.reference.clone()).or_insert(0) += 1;
                }
            }
        }
    }

    let mentions = if unresolved_names.is_empty() {
        "-".to_string()
    } else {
        unresolved_names
            .keys()
            .cloned()
            .collect::<Vec<_>>()
            .join(",")
    };
    println!(
        "bgm maps={maps} tracks={} (f1={f1} f2={f2} f3={f3})",
        f1 + f2 + f3
    );
    println!(
        "resolved={} (exact={exact} stem={stem}) unresolved={unresolved} ({mentions})",
        exact + stem
    );
    println!(
        "delay={} vol={}",
        delays
            .iter()
            .map(|(delay, count)| format!("{delay}x{count}"))
            .collect::<Vec<_>>()
            .join(" "),
        volumes
            .iter()
            .map(|(volume, count)| format!("{volume}x{count}"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    for reference in &stem_refs {
        println!("  stem {reference}");
    }
    for (name, count) in &unresolved_names {
        println!("  unresolved {name} x{count}");
    }
    if failures > 0 {
        ExitCode::from(3)
    } else {
        ExitCode::SUCCESS
    }
}

fn damage(client: &Path) -> ExitCode {
    let ressound = client.join("ressound");
    let ressystem = client.join("ressystem");
    let path = ressystem.join("DamageSoundInfo.shn");
    if !ressound.is_dir() {
        eprintln!("ressound not found: {}", ressound.display());
        return ExitCode::from(5);
    }
    if !path.is_file() {
        eprintln!("DamageSoundInfo not found: {}", path.display());
        return ExitCode::from(5);
    }
    let data = match std::fs::read(&path) {
        Ok(data) => data,
        Err(err) => {
            eprintln!("read {}: {err}", path.display());
            return ExitCode::from(3);
        }
    };
    let parsed = match parse_shn(&data, "DamageSoundInfo") {
        Ok(parsed) => parsed,
        Err(err) => {
            eprintln!("parse {}: {err}", path.display());
            return ExitCode::from(3);
        }
    };
    let table = match load_damage(&parsed) {
        Ok(table) => table,
        Err(err) => {
            eprintln!("interpret {}: {err}", path.display());
            return ExitCode::from(3);
        }
    };
    let index = match SoundIndex::build(&ressound) {
        Ok(index) => index,
        Err(err) => {
            eprintln!("index {}: {err}", ressound.display());
            return ExitCode::from(3);
        }
    };

    let refs = plan_damage(&table, &index);
    let mut exact = 0usize;
    let mut stem = 0usize;
    let mut unresolved = 0usize;
    let mut unresolved_names: BTreeMap<String, usize> = BTreeMap::new();
    for reference in &refs {
        match reference.state {
            SoundRefState::Resolved => exact += 1,
            SoundRefState::ResolvedStem => stem += 1,
            SoundRefState::Unresolved => {
                unresolved += 1;
                *unresolved_names
                    .entry(reference.reference.clone())
                    .or_insert(0) += 1;
            }
            SoundRefState::Skipped => {}
        }
    }

    for row in &table.rows {
        let mut names: Vec<String> = Vec::with_capacity(1 + row.cells.len());
        names.push(row.armor_key.clone());
        names.extend(row.cells.iter().map(|cell| {
            if cell.is_empty() {
                "-".to_string()
            } else {
                cell.clone()
            }
        }));
        let states: Vec<&str> = (0..=row.cells.len())
            .map(|cell| {
                refs.iter()
                    .find(|entry| entry.row == row.index && entry.cell == cell)
                    .map(|entry| ref_label(entry.state))
                    .unwrap_or("skipped")
            })
            .collect();
        println!(
            "  {}: {} | resolve: {}",
            row.index,
            names.join("/"),
            states.join(",")
        );
    }
    println!(
        "damage rows={} cols=11 refs={} resolved={} unresolved={} ({} names)",
        table.rows.len(),
        refs.len(),
        exact + stem,
        unresolved,
        unresolved_names.len()
    );
    for (name, count) in &unresolved_names {
        println!("  unresolved {name} x{count}");
    }
    ExitCode::SUCCESS
}

fn ambience(client: &Path) -> ExitCode {
    let ressound = client.join("ressound");
    let ressystem = client.join("ressystem");
    let ambience_dir = ressystem.join("AmbienceSound");
    if !ressound.is_dir() {
        eprintln!("ressound not found: {}", ressound.display());
        return ExitCode::from(5);
    }
    if !ambience_dir.is_dir() {
        eprintln!("AmbienceSound not found: {}", ambience_dir.display());
        return ExitCode::from(5);
    }
    let index = match SoundIndex::build(&ressound) {
        Ok(index) => index,
        Err(err) => {
            eprintln!("index {}: {err}", ressound.display());
            return ExitCode::from(3);
        }
    };

    let entries = match std::fs::read_dir(&ambience_dir) {
        Ok(entries) => entries,
        Err(err) => {
            eprintln!("read {}: {err}", ambience_dir.display());
            return ExitCode::from(5);
        }
    };
    let mut tables: Vec<PathBuf> = Vec::new();
    let mut foreign: Vec<String> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let is_shn = path
            .extension()
            .and_then(|extension| extension.to_str())
            .map(|extension| extension.eq_ignore_ascii_case("shn"))
            .unwrap_or(false);
        if is_shn {
            tables.push(path);
        } else if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
            foreign.push(name.to_string());
        }
    }
    tables.sort();
    foreign.sort();

    let mut table_count = 0usize;
    let mut table_failures = 0usize;
    let mut rows_total = 0usize;
    let mut f1 = 0usize;
    let mut f2 = 0usize;
    let mut f3 = 0usize;
    let mut exact = 0usize;
    let mut stem = 0usize;
    let mut unresolved = 0usize;
    let mut rows_without_file = 0usize;
    let mut zone_ry_nonzero = 0usize;
    let mut zone_angle_nonzero = 0usize;
    let mut unresolved_names: BTreeMap<String, usize> = BTreeMap::new();

    for path in &tables {
        let data = match std::fs::read(path) {
            Ok(data) => data,
            Err(err) => {
                eprintln!("read {}: {err}", path.display());
                table_failures += 1;
                continue;
            }
        };
        let stem_name = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("table");
        let parsed = match parse_shn(&data, stem_name) {
            Ok(table) => table,
            Err(err) => {
                eprintln!("parse {}: {err}", path.display());
                table_failures += 1;
                continue;
            }
        };
        let table = match load_ambience(stem_name, &parsed) {
            Ok(table) => table,
            Err(err) => {
                eprintln!("interpret {}: {err}", path.display());
                table_failures += 1;
                continue;
            }
        };
        table_count += 1;
        rows_total += table.rows.len();
        let plan = plan_ambience(&table, &index);
        println!("table {} rows={}", table.map_key, table.rows.len());
        for row in &table.rows {
            let read = |field: usize| row.files[field].as_deref().unwrap_or("-");
            let states: Vec<&'static str> = (0..3)
                .map(|field| {
                    let state = plan
                        .get(row.index * 3 + field)
                        .map(|sound| sound.state)
                        .unwrap_or(SoundRefState::Skipped);
                    ref_label(state)
                })
                .collect();
            println!(
                "  {}: {} | {}/{}/{} | c=({:.0},{:.0}) r=({:.0},{:.0}) a={:.0} v={} t={} | resolve: {}",
                row.index,
                row.name,
                read(0),
                read(1),
                read(2),
                row.zone.center[0],
                row.zone.center[1],
                row.zone.radius[0],
                row.zone.radius[1],
                row.zone.angle_deg,
                row.volume,
                row.sound_type,
                states.join(",")
            );
            if row.files.iter().all(Option::is_none) {
                rows_without_file += 1;
            }
            if row.files[0].is_some() {
                f1 += 1;
            }
            if row.files[1].is_some() {
                f2 += 1;
            }
            if row.files[2].is_some() {
                f3 += 1;
            }
            if row.zone.radius[1] != 0.0 {
                zone_ry_nonzero += 1;
            }
            if row.zone.angle_deg != 0.0 {
                zone_angle_nonzero += 1;
            }
            for field in 0..3 {
                let Some(sound) = plan.get(row.index * 3 + field) else {
                    continue;
                };
                match sound.state {
                    SoundRefState::Skipped => {}
                    SoundRefState::Unresolved => {
                        unresolved += 1;
                        *unresolved_names.entry(sound.reference.clone()).or_insert(0) += 1;
                    }
                    SoundRefState::Resolved => exact += 1,
                    SoundRefState::ResolvedStem => stem += 1,
                }
            }
        }
    }

    println!(
        "ambience tables={table_count} rows={rows_total} refs={} (f1={f1} f2={f2} f3={f3})",
        f1 + f2 + f3
    );
    println!(
        "resolved={} (exact={exact} stem={stem}) unresolved={unresolved} ({} names)",
        exact + stem,
        unresolved_names.len()
    );
    println!(
        "rows_without_file={rows_without_file} zone_ry_nonzero={zone_ry_nonzero} zone_angle_nonzero={zone_angle_nonzero}"
    );
    println!(
        "foreign={}",
        if foreign.is_empty() {
            "-".to_string()
        } else {
            foreign.join(",")
        }
    );
    for (name, count) in &unresolved_names {
        println!("  unresolved {name} x{count}");
    }
    if table_failures > 0 {
        ExitCode::from(3)
    } else {
        ExitCode::SUCCESS
    }
}
