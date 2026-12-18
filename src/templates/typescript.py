from glob import glob
from shutil import which

run([which("npm") or "npm", "install", "--install-links"], check=True)
run([
    "node", "node_modules/typescript/bin/tsc", "--strict", "--types", "node",
    "--module", "nodenext", "--outDir", "dist", *glob("*.ts"),
], check=True)
