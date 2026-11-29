#pragma once

#include <windows.h>
#include "../publisher/widget_bridge_protocol.h"

// This is a layout engine only. A build-specific Explorer adapter must call
// it on the taskbar's XAML thread with the live SystemTrayFrameGrid ABI pointer.
// It deliberately does not discover Explorer internals or query HID.
extern "C" {
    struct QuotaHubTaskbarXamlStatus {
        unsigned int consecutiveFailures;
        int attached;
        int disabled;
    };

    __declspec(dllexport) HRESULT WINAPI QuotaHubTaskbarXamlAttach(void* trayAbi, BOOL primaryHorizontalTaskbar);
    // Accepts the XamlRoot.Content() UIElement supplied by a separately
    // verified private taskbar bridge. Finds the unique tray and chevron.
    __declspec(dllexport) HRESULT WINAPI QuotaHubTaskbarXamlAttachTree(void* rootContentAbi, BOOL primaryHorizontalTaskbar);
    // Production gate: confirms the supplied HWND is the primary horizontal
    // Shell_TrayWnd before using the visual-tree adapter.
    __declspec(dllexport) HRESULT WINAPI QuotaHubTaskbarXamlAttachVerifiedTaskbarTree(void* rootContentAbi, HWND taskbarWindow);
    __declspec(dllexport) HRESULT WINAPI QuotaHubTaskbarXamlDetach();
    __declspec(dllexport) HRESULT WINAPI QuotaHubTaskbarXamlTreeRebuilt(void* newTrayAbi, BOOL primaryHorizontalTaskbar);
    __declspec(dllexport) HRESULT WINAPI QuotaHubTaskbarXamlTreeRebuiltTree(void* rootContentAbi, BOOL primaryHorizontalTaskbar);
    __declspec(dllexport) HRESULT WINAPI QuotaHubTaskbarXamlTreeRebuiltVerifiedTaskbarTree(void* rootContentAbi, HWND taskbarWindow);
    __declspec(dllexport) HRESULT WINAPI QuotaHubTaskbarXamlResetCircuitBreaker();
    __declspec(dllexport) HRESULT WINAPI QuotaHubTaskbarXamlGetStatus(QuotaHubTaskbarXamlStatus* status);
    __declspec(dllexport) HRESULT WINAPI QuotaHubTaskbarXamlSetLogPath(wchar_t const* absolutePath);
    __declspec(dllexport) HRESULT WINAPI QuotaHubTaskbarXamlSetInputTarget(HWND window, UINT message);
    __declspec(dllexport) HRESULT WINAPI QuotaHubTaskbarXamlUpdateSurface(
        std::uint32_t const* premultipliedBgra, std::uint32_t widthPx, std::uint32_t heightPx,
        std::uint32_t dpi, widget_bridge::Rect const* itemRects, std::uint64_t const* itemIds,
        std::int32_t const* itemAnchors, std::uint32_t itemCount, BOOL individual,
        std::uint64_t sessionId, std::uint32_t generation);
    __declspec(dllexport) HRESULT WINAPI QuotaHubTaskbarXamlSetWidgetLayout(
        BOOL individual, std::uint64_t const* itemIds, std::int32_t const* itemAnchors,
        std::uint32_t itemCount, std::int32_t desiredGridColumn, BOOL positionLocked, BOOL centralPosition);
    __declspec(dllexport) HRESULT WINAPI QuotaHubTaskbarXamlSetWidgetPosition(std::int32_t desiredGridColumn, BOOL positionLocked);
    __declspec(dllexport) HRESULT WINAPI QuotaHubTaskbarXamlGetWidgetScreenRect(HWND taskbarWindow, RECT* screenRect);
    __declspec(dllexport) HRESULT WINAPI QuotaHubTaskbarXamlSetWidgetVisible(BOOL visible);
}
