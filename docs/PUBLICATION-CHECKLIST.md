# Human review before publication

- Choose the official GitHub owner/name, maintainers, and a private security
  contact. No remote is configured in this preparation repository.
- Review the complete source history snapshot, BatteryHub attribution, GPL
  notices, generated source archive, and issue templates.
- Recheck dependency and license audits. Enable repository secret scanning and
  push protection after creating the public repository.
- Configure immutable release trust before enabling any remote updater. QuotaHub
  has no release endpoint, signing key, or remote updater enabled yet.
- Build the tray installer with a trusted local Inno Setup compiler; that tool
  was not present in this environment. Check `docs/INSTALLER-DISTRIBUTION.md`.
- Run the native XAML adapter on the exact supported Windows build, including
  Grouped/Individual layouts, DPI, positions, lock, startup, and failure
  recovery. Do not broaden its exact Explorer/PDB gates from static review.
- Test coexistence with BatteryHub in both start/exit orders on the target PC.
- Measure idle/interacting CPU, working/private memory, and write frequency on
  the target PC. No comparable live benchmark was run in this pass.
- Review the draft-release workflow and release notes. It was not dispatched;
  nothing was uploaded or published.
