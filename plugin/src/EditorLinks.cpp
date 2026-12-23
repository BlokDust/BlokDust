// Links the page asks the plugin to open or share: the browser, or on iPad the clipboard and the
// share menu.
#include "PluginEditor.h"

namespace blokdust::plugin {

void BlokDustEditor::openLink(const juce::var& message) {
  const auto url = message.getProperty("url", "").toString();
  if (!url.startsWith("https://"))
    return;
#if JUCE_IOS
  // iPadOS gives an AUv3 no way to open Safari: the link goes to the clipboard,
  // with a note. The BlokDust app itself opens links as usual.
  if (juce::SystemStats::isRunningInAppExtensionSandbox()) {
    juce::SystemClipboard::copyTextToClipboard(url);
    systemLog("link: copied to the clipboard (extension)");
    linkNote_ = juce::NativeMessageBox::showScopedAsync(
        juce::MessageBoxOptions::makeOptionsOk(juce::MessageBoxIconType::InfoIcon, "Link copied",
                                               "BlokDust can't open Safari from inside another "
                                               "app. Paste the link into Safari to open it.")
            .withAssociatedComponent(this),
        nullptr);
    return;
  }
#endif
  juce::URL(url).launchInDefaultBrowser();
}

void BlokDustEditor::share(const juce::var& message) {
  const auto url = message.getProperty("url", "").toString();
  if (!url.startsWith("https://"))
    return;
#if JUCE_IOS
  systemLog("share: menu opened");
  const int x = message.getProperty("x", getWidth() / 2),
            y = message.getProperty("y", getHeight() / 2);
  shareLink(*this, url, {x - 20, y - 20, 40, 40});
#else
  juce::URL(url).launchInDefaultBrowser();
#endif
}

}  // namespace blokdust::plugin
