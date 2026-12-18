// Host-test hooks on the editor's bd_ready (environment variables set only by the host tests).
#include "EditorTestHooks.h"

namespace blokdust::plugin::testhooks {

void onReady(juce::WebBrowserComponent& web, const juce::var& ready) {
  // Test hook: report the UI round-trip to a file when BLOKDUST_DIAG_FILE is set
  // (host tests only).
  if (juce::SystemStats::getEnvironmentVariable("BLOKDUST_SUPPORT_SMOKE", {}) == "1") {
    // Explicit test-host mode: exercise the actual WebView form and its
    // cross-origin HTTP submission.
    web.evaluateJavascript(R"JS((() => {
     let reportId = '';
     const originalFetch = window.fetch.bind(window);
     window.fetch = async (...args) => {
       const response = await originalFetch(...args);
       if (String(args[0]).includes('/api/support') && response.ok) reportId = (await response.clone().json()).id;
       return response;
     };
     const initialise = () => {
     const settings = window.__bd_probe.scene.SettingsPanel;
     if (!settings.MenuItems[1]) { setTimeout(initialise, 50); return; }
     settings._OpenTab = 1; settings.OpenPanel();
     document.getElementById('feedback-message').value = 'Native plugin support smoke test';
     document.getElementById('feedback-panel').requestSubmit();
     let tries = 0;
     const timer = setInterval(() => {
       const status = document.getElementById('feedback-status').textContent;
       // the form's status line (owner, 2026-11-18: no thanks line)
       const success = status === 'Message sent';
       if (success || ++tries >= 120) {
         clearInterval(timer);
         window.__JUCE__.backend.emitEvent('bd_supportSmoke', { success, status, id: reportId });
       }
     }, 100);
     }; initialise();
   })())JS");
  } else if (auto path = juce::SystemStats::getEnvironmentVariable("BLOKDUST_DIAG_FILE", {});
             path.isNotEmpty()) {
    if (juce::SystemStats::getEnvironmentVariable("BLOKDUST_TEST_POWER_OFF", {}) == "1")
      web.evaluateJavascript("window.__bd_probe.scene.setWorldPower(false)");
    juce::File(path).replaceWithText(juce::JSON::toString(ready, true));
  }
}

}  // namespace blokdust::plugin::testhooks
