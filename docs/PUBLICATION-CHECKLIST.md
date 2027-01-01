# Before publishing 0.45.0

- [ ] Approve the README proposal, then move `README.next.md` / `README.next.es.md` over `README.md` / `README.es.md` and fix the two language links.
- [ ] Rebuild the packages from the final commit (`Build-QuotaHub-Package.ps1 -NativePreview -PdbPath <Taskbar.pdb> -InnoCompiler <ISCC.exe>`) and publish them with `SHA256SUMS.txt`.
- [ ] Review the brand terms for the provider logos in `res/RESET-LOGOS.md`.
- [ ] Enable private vulnerability reporting (repository settings, Code security).
- [ ] Binaries are unsigned; keep that stated in the release notes.
- [ ] Remote updates stay disabled: no signing key is configured.
