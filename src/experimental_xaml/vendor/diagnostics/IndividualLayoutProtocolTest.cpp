#include "../publisher/widget_bridge_protocol.h"
#include "StableDiagnosticGate.h"

#include <cstdio>
#include <cwchar>
#include <cstring>
#include <initializer_list>
#include <memory>

using namespace widget_bridge;

int main() {
    using Gate = quotahub::diagnostics::StableDiagnosticGate<2>;
    Gate gate;
    const Gate::Key a{1, 2}, b{1, 3};
    if (!gate.ShouldLog(a, 0, true) || gate.ShouldLog(a, 1000, true) ||
        gate.ShouldLog(a, 59999, true) || !gate.ShouldLog(a, 60000, true) ||
        !gate.ShouldLog(b, 60001, true) || gate.ShouldLog(b, 60002, true) ||
        !gate.ShouldLog(b, 60003, false) || !gate.ShouldLog(b, 60004, false) ||
        !gate.ShouldLog(b, 60005, true) || gate.ShouldLog(b, 60006, true) ||
        !gate.ShouldLog(b, 5, true)) return 33;
    gate.Reset();
    if (!gate.ShouldLog(b, 6, true)) return 34;
    std::puts("PASS: stable diagnostic sampling, transitions, errors, reset and clock regression");
    if (std::wcscmp(kMappingPrefix, L"Local\\QuotaHub.Experimental.WidgetSurface.v5.") != 0 ||
        std::wcscmp(kSurfaceChangedMessage, L"QuotaHub.Experimental.WidgetSurface.Changed.v5") != 0 ||
        kVersion != 5) return 32;
    InputKind peerKind{}; int peerItem=-1;
    if (!DecodeInput(EncodeInput(InputKind::DragCommit,4095),peerKind,peerItem)||peerKind!=InputKind::DragCommit||peerItem!=4095) return 31;
    if (!CanReuseInactiveMapping(true, false, IntegrationState::Traditional) ||
        !CanReuseInactiveMapping(true, false, IntegrationState::Failed) ||
        CanReuseInactiveMapping(false, false, IntegrationState::Failed) ||
        CanReuseInactiveMapping(true, true, IntegrationState::Failed) ||
        CanReuseInactiveMapping(true, false, IntegrationState::Ready)) return 7;
    if (!CanKeepPreviousReadySlot(true, IntegrationState::Ready, true, true) ||
        CanKeepPreviousReadySlot(false, IntegrationState::Ready, true, true) ||
        CanKeepPreviousReadySlot(true, IntegrationState::Requested, true, true) ||
        CanKeepPreviousReadySlot(true, IntegrationState::Ready, false, true) ||
        CanKeepPreviousReadySlot(true, IntegrationState::Ready, true, false)) return 8;

    for (auto kind : {InputKind::ModuleDragCommit, InputKind::ModuleHover, InputKind::ModuleLeave}) {
        const auto packed = EncodeInput(kind, 1);
        InputKind decoded{};
        int item = -1;
        if (!packed || !DecodeInput(packed, decoded, item) || decoded != kind || item != 1) return 1;
    }

    for (ModuleDrop expected : {ModuleDrop{-4097, 63, true}, ModuleDrop{0, 1, false}, ModuleDrop{17, -1, false}, ModuleDrop{4095, -1, false}}) {
        ModuleDrop actual{};
        if (!DecodeModuleDrop(EncodeModuleDrop(expected.anchor, expected.targetItem, expected.before), actual) ||
            actual.anchor != expected.anchor || actual.targetItem != expected.targetItem || actual.before != expected.before) return 10;
    }
    if (EncodeModuleDrop(-4098, -1, false) || EncodeModuleDrop(0, 64, false)) return 11;

    auto frame = std::make_unique<SharedSurface>();
    frame->magic = kMagic;
    frame->version = kVersion;
    frame->sessionId = 1;
    frame->flags = 8u;
    frame->desiredGridColumn = -1;
    frame->widthPx = 20;
    frame->heightPx = 10;
    frame->dpi = 96;
    frame->itemCount = 2;
    frame->pixelBytes = 20u * 10u * sizeof(std::uint32_t);
    frame->itemRects[0] = {0, 0, 10, 10};
    frame->itemRects[1] = {10, 0, 20, 10};
    frame->itemIds[0] = 0x1001;
    frame->itemIds[1] = 0x1002;
    frame->itemAnchors[0] = -2;
    frame->itemAnchors[1] = 2;
    if (!ValidFrame(*frame)) return 2;
    if (!ValidSlot({100, 100, 120, 110}, *frame) || ValidSlot({100, 100, 119, 110}, *frame)) return 3;

    frame->itemIds[1] = frame->itemIds[0];
    if (ValidFrame(*frame)) return 4;
    frame->itemIds[1] = 0x1002;
    frame->itemAnchors[1] = kMinGridAnchor - 1;
    if (ValidFrame(*frame)) return 5;
    frame->itemAnchors[1] = 2;
    frame->flags = 0;
    if (!ValidSlot({100, 100, 120, 110}, *frame) || ValidSlot({100, 100, 150, 110}, *frame)) return 6;
    frame->flags = 16u;
    if (!ValidFrame(*frame) || !ValidSlot({100, 100, 120, 110}, *frame) ||
        ValidSlot({100, 100, 121, 110}, *frame)) return 7;
    frame->flags = 32u;
    if (ValidFrame(*frame)) return 8;

    std::puts("PASS: centered and Individual frames, module input, committed-slot transitions, and validation");
    return 0;
}
