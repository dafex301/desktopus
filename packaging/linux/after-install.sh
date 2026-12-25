#!/bin/sh
# Makes the new device rules work without a restart. Never stops the installation.
modprobe i2c-dev 2>/dev/null || true
udevadm control --reload 2>/dev/null || true
udevadm trigger --subsystem-match=hidraw --subsystem-match=i2c-dev 2>/dev/null || true
