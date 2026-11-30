fn lookup(key: &str) -> Option<&'static str> {
    Some(match key {
        ".py" | ".ipynb" => "python",
        ".js" | ".mjs" | ".cjs" => "javascript",
        ".ts" => "typescript",
        ".tsx" => "tsx",
        ".jsx" => "jsx",
        ".java" => "java",
        ".kt" | ".kts" => "kotlin",
        ".cs" => "csharp",
        ".vb" => "vbnet",
        ".rb" => "ruby",
        ".php" => "php",
        ".go" => "go",
        ".rs" => "rust",
        ".swift" => "swift",
        ".dart" => "dart",
        ".scala" => "scala",
        ".lua" => "lua",
        ".pl" => "perl",
        ".groovy" => "groovy",
        ".clj" => "clojure",
        ".hs" => "haskell",
        ".ex" | ".exs" => "elixir",
        ".r" => "r",
        ".jl" => "julia",
        ".c" | ".h" => "c",
        ".cpp" | ".hpp" | ".cc" | ".cxx" | ".hh" | ".hxx" => "cpp",
        ".ino" => "arduino",
        ".html" | ".htm" => "html",
        ".xml" | ".svg" | ".csproj" | ".vbproj" | ".fsproj" | ".props" | ".targets"
        | ".xaml" | ".plist" => "xml",
        ".css" => "css",
        ".scss" => "scss",
        ".sass" => "sass",
        ".less" => "less",
        ".vue" => "vue",
        ".md" => "markdown",
        ".tex" => "latex",
        ".txt" => "text",
        ".json" => "json",
        ".jsonc" => "jsonc",
        ".yaml" | ".yml" => "yaml",
        ".toml" => "toml",
        ".ini" | ".cfg" | ".conf" => "ini",
        ".env" => "env",
        ".sh" | ".bash" | ".zsh" => "bash",
        ".ps1" => "powershell",
        ".bat" | ".cmd" => "batch",
        ".sql" => "sql",
        ".csv" => "csv",
        "dockerfile" | ".dockerfile" => "docker",
        ".cshtml" | ".razor" => "razor",
        ".gradle" => "gradle",
        "makefile" => "makefile",
        "cmakelists.txt" | ".cmake" => "cmake",
        ".log" => "log",
        ".fs" => "fsharp",
        ".proto" => "protobuf",
        ".graphql" | ".gql" => "graphql",
        ".tf" => "hcl",
        _ => return None,
    })
}

pub fn detect_language(file_name: &str) -> &'static str {
    let lower = file_name.to_lowercase();
    if let Some(l) = lookup(&lower) {
        return l;
    }
    if let Some(idx) = lower.rfind('.') {
        if let Some(l) = lookup(&lower[idx..]) {
            return l;
        }
    }
    "text"
}