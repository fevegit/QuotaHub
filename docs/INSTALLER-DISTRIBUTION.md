# Installer tool licensing

QuotaHub's native-preview installer uses Inno Setup. The compiler is a maintainer build tool and is not bundled in the portable package or installed for end users. The local compiler previously confirmed for this workstation is Inno Setup 6.7.3. As of 2026-11-30, the official revision history lists 6.7.4 (2026-10-28), which fixes a RedirectionGuard inheritance issue affecting child processes started by Setup. QuotaHub's optional post-install launch uses Inno Setup's `[Run]` `postinstall` mechanism. Recheck and prefer a current verified compiler before public production distribution.

The official purchase terms do not ask non-commercial users to buy a license. They define a commercial user as a for-profit organization or individual/freelancer exceeding USD 5,000 annual revenue; monetary donations for open-source/freeware count toward that threshold. The vendor asks commercial users to purchase a license. The repository now links to Ko-fi through `.github/FUNDING.yml`; donation totals are not tracked here. Reassess the current terms against total annual revenue (including monetary donations for open-source/freeware) before using Inno Setup commercially; CI machines that invoke the compiler count as users under those terms.

- [Official commercial license terms](https://jrsoftware.org/inno-setup/purchase)
- [Official Inno Setup revision history](https://jrsoftware.org/files/is6-whatsnew.htm)

The GPL obligations for QuotaHub are independent of Inno Setup's maintainer licensing. Include the corresponding source, `LICENSE`, and third-party notices with binary distributions.
