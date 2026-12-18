// Host-test hooks on the editor's bd_ready (EditorTestHooks.cpp).
#pragma once

#include <juce_gui_extra/juce_gui_extra.h>

namespace blokdust::plugin::testhooks {

/// The page reported ready (`ready`): report the round-trip to BLOKDUST_DIAG_FILE, or run the
/// support smoke (BLOKDUST_SUPPORT_SMOKE) or power the world off (BLOKDUST_TEST_POWER_OFF).
void onReady(juce::WebBrowserComponent& web, const juce::var& ready);

}  // namespace blokdust::plugin::testhooks
