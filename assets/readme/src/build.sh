#!/bin/sh
# Regenerates the animated README demos in assets/readme/ (Python 3, no dependencies).
set -eu
d=$(cd "$(dirname "$0")" && pwd)
python3 "$d/demo1.py" "$d/../demo-dictate.svg"
python3 "$d/demo2.py" "$d/../demo-cleanup.svg"
python3 "$d/demo3.py" "$d/../demo-styles.svg"
python3 "$d/demo4.py" "$d/../demo-command.svg"
python3 "$d/demo5.py" "$d/../demo-local.svg"
