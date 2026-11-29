# Compatibility

The tray application is the fallback for unsupported Windows/taskbar layouts.
The native XAML preview is experimental and is limited to the exact Windows
build, Explorer architecture, taskbar DLL, PDB GUID/age, and hashes checked by
the current host. A successful compile or a matching public symbol file does
not establish compatibility with another Windows build.

The current adapter supports the verified horizontal taskbar layout. Vertical,
secondary-monitor, centered-slot reservation, and other Windows builds require
separate live Explorer validation before being listed as supported. Do not
restart Explorer or patch system files to test compatibility.

Grouped/Individual layouts, DPI scaling, animation preference, and drag
positioning are implemented in the app, but their complete matrix across DPI,
multi-monitor, and simultaneous BatteryHub sessions still needs manual Windows
validation. No hardware is required for QuotaHub itself.
