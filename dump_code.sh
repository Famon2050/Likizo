#!/bin/bash
OUTPUT="../likizo_codebase_dump.txt"
echo "Generating codebase dump..." > $OUTPUT
echo "==================================" >> $OUTPUT

# Dump Rust files
find src-tauri/src -name "*.rs" -o -name "Cargo.toml" | while read file; do
  echo "" >> $OUTPUT
  echo "// ==========================================" >> $OUTPUT
  echo "// FILE: $file" >> $OUTPUT
  echo "// ==========================================" >> $OUTPUT
  cat "$file" >> $OUTPUT
done

# Dump React/TS files
find src -name "*.tsx" -o -name "*.ts" -o -name "*.css" | while read file; do
  echo "" >> $OUTPUT
  echo "// ==========================================" >> $OUTPUT
  echo "// FILE: $file" >> $OUTPUT
  echo "// ==========================================" >> $OUTPUT
  cat "$file" >> $OUTPUT
done

# Dump config files
for file in package.json vite.config.ts tsconfig.json; do
  echo "" >> $OUTPUT
  echo "// ==========================================" >> $OUTPUT
  echo "// FILE: $file" >> $OUTPUT
  echo "// ==========================================" >> $OUTPUT
  cat "$file" >> $OUTPUT
done

echo "Done! Generated $OUTPUT"
