# Human review before publication

- Choose the official GitHub owner/name, maintainers, and private security contact. No remote is configured in this preparation repository.
- Review source history, BatteryHub attribution, GPL notices, source archive and issue templates.
- Recheck dependency/license audits and enable secret scanning/push protection after repository setup.
- QuotaHub Inno Setup 6.7.3 tray installer and portable ZIP are built under `artifacts/QuotaHub-0.42.0-clean-with-setup/`; they were not executed. Installer channel is tray-only.
- QuotaHub native preview remains separate. Do not stage symbols while its native host is active. Its current active processes blocked the approved symbol staging guard; exact PDB staging and package build remain pending.
- QuotaHub release authentication/rollback is not complete: current offline ZIP staging accepts an externally supplied SHA-256 but no publisher signature and does not switch/rollback an installation. Keep remote release access off.
- Complete the security audit and resolve/accept chrono's maintenance risk before stable release.
- Run controlled native-XAML checks on the exact supported Windows build, including Grouped/Individual layout, DPI, central placement, lock, startup and failure recovery. Do not broaden exact Explorer/PDB gates from static review.
- Test QuotaHub/BatteryHub coexistence and visual parity in both start/exit orders, then measure idle/interacting/simultaneous CPU, memory and writes.
- Review draft-release workflows and signing policy. Nothing was uploaded or published.

