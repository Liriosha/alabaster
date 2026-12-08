const { exec } = require("child_process");
const fs = require("fs");

const path = require("path");

function writeSummary(markdown) {
  fs.appendFileSync(process.env.GITHUB_STEP_SUMMARY, markdown + "\n");
}

exec(
  "cargo fmt --all  -- --emit json --unstable-features",
  (err, stdout, stderr) => {
    writeSummary("# Report");

    if (err) {
      console.error(stderr || err.message);
      writeSummary("Failed to run rustfmt, please check the log.");
      process.exitCode = 1;
      return;
    }

    try {
      const files = JSON.parse(stdout);

      if (files.length > 0) {
        writeSummary(`### ${files.length} file(s) need formatting`);

        for (const file of files) {
          writeSummary(`#### \`${path.relative(process.cwd(), file.name)}\``);
          if (file.mismatches.length == 1) {
            writeSummary(
              `Found **${file.mismatches.length}** formatting mismatch.`,
            );
          } else {
            writeSummary(
              `Found **${file.mismatches.length}** formatting mismatches.`,
            );
          }
        }

        process.exitCode = 1;
      } else {
        writeSummary("## All files are correctly formatted!");
      }
    } catch (error) {
      console.error("Failed to parse rustfmt JSON:", error);
      writeSummary("Failed to parse rustfmt output, please check the log.");
      process.exitCode = 1;
    }
  },
);
