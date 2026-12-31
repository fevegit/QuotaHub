#!/bin/sh
set -eu
systemctl disable --now quotahub-reset.service
rm -f /etc/systemd/system/quotahub-reset.service
systemctl daemon-reload
# Preserve configuration and event history for recovery.
echo "Service disabled. Configuration and history retained."
