// Host-test hooks on the editor's bd_ready (EditorTestHooks.cpp).
#pragma once

#include <juce_gui_extra/juce_gui_extra.h>

namespace blokdust::plugin::testhooks {

/// The page reported ready: report it to BLOKDUST_DIAG_FILE and run the BLOKDUST_TEST_* checks,
/// or run the support smoke (BLOKDUST_SUPPORT_SMOKE).
void onReady(juce::WebBrowserComponent& web, const juce::var& ready);

}  // namespace blokdust::plugin::testhooks
