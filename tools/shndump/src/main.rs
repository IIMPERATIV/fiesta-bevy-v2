use std::path::Path;
use std::process::ExitCode;

use fiesta_shn::{ShnEncoding, ShnRegistry, parse_shn_with_encoding};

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
        "--sweep" => {
            let Some(dir) = args.get(1) else {
                usage();
                return ExitCode::from(2);
            };
            sweep(Path::new(dir), encoding(&args))
        }
        "--tables" => {
            let Some(dir) = args.get(1) else {
                usage();
                return ExitCode::from(2);
            };
            tables(Path::new(dir), encoding(&args))
        }
        path => dump(
            Path::new(path),
            args.iter().any(|a| a == "--columns"),
            args.iter()
                .position(|a| a == "--rows")
                .and_then(|i| args.get(i + 1))
                .and_then(|v| v.parse().ok())
                .unwrap_or(12),
            encoding(&args),
        ),
    }
}

fn usage() {
    eprintln!("shndump 0.1.0");
    eprintln!("  shndump <file.shn> [--columns] [--rows N] [--encoding cp949|big5|utf8|latin1]");
    eprintln!("  shndump --sweep <dir> [--encoding ...]");
    eprintln!("  shndump --tables <dir> [--encoding ...]");
}

fn encoding(args: &[String]) -> ShnEncoding {
    args.iter()
        .position(|arg| arg == "--encoding")
        .and_then(|index| args.get(index + 1))
        .and_then(|value| value.parse().ok())
        .unwrap_or_default()
}

fn dump(path: &Path, show_columns: bool, rows: usize, encoding: ShnEncoding) -> ExitCode {
    let data = match std::fs::read(path) {
        Ok(data) => data,
        Err(err) => {
            eprintln!("read {}: {err}", path.display());
            return ExitCode::FAILURE;
        }
    };
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("table");
    let table = match parse_shn_with_encoding(&data, stem, encoding) {
        Ok(table) => table,
        Err(err) => {
            eprintln!("parse {}: {err}", path.display());
            return ExitCode::FAILURE;
        }
    };
    println!("file          {}", path.display());
    println!("encoding      {}", table.encoding);
    println!("header        0x{:08X}", table.header);
    println!("columns       {}", table.columns.len());
    println!("rows          {}", table.rows.len());
    println!("record length {}", table.record_length);
    if show_columns {
        for (i, column) in table.columns.iter().enumerate() {
            println!(
                "  [{i:>2}] {:<28} type={:<3} len={}",
                column.name, column.code, column.length
            );
        }
    }
    println!("  {}", table.column_names().join(" | "));
    for (i, row) in table.rows.iter().take(rows).enumerate() {
        let values: Vec<String> = row.values.iter().map(|v| v.display()).collect();
        println!("  {i:>4}: {}", values.join(" | "));
    }
    ExitCode::SUCCESS
}

fn registry(dir: &Path, encoding: ShnEncoding) -> ShnRegistry {
    // A COMPACT root has three SHN sources. Scanning those directly avoids
    // counting the same file twice through the broad `dir` walk.
    let compact = [
        dir.join("Client").join("ressystem"),
        dir.join("Client").join("shader").join("ressystem"),
        dir.join("Server").join("9Data").join("Shine"),
    ];
    if compact.iter().all(|path| path.is_dir()) {
        ShnRegistry::with_encoding(compact.to_vec(), encoding)
    } else {
        ShnRegistry::with_encoding(vec![dir.to_path_buf()], encoding)
    }
}

fn sweep(dir: &Path, encoding: ShnEncoding) -> ExitCode {
    let mut reg = registry(dir, encoding);
    let report = reg.scan();
    println!("shn files     {}", report.files);
    println!("parsed        {}", report.parsed);
    println!("tables        {}", reg.len());
    println!("rows          {}", report.rows);
    println!("columns       {}", report.columns);
    println!("text pools    {}", report.tailed.len());
    println!("failed        {}", report.failed.len());
    for (path, err) in report.failed.iter().take(20) {
        println!("  {} : {err}", path.display());
    }
    if report.failed.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn tables(dir: &Path, encoding: ShnEncoding) -> ExitCode {
    let mut reg = registry(dir, encoding);
    let report = reg.scan();
    let mut names: Vec<&String> = reg.tables.keys().collect();
    names.sort();
    for name in names {
        let table = &reg.tables[name];
        println!(
            "  {:<40} rows={:<6} cols={:<4} reclen={}",
            table.name,
            table.rows.len(),
            table.columns.len(),
            table.record_length
        );
    }
    println!("tables {} / files {} / failed {}", reg.len(), report.files, report.failed.len());
    ExitCode::SUCCESS
}
