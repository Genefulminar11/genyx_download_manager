// Genyx Download Manager (GDM) - Extension Background Service Worker
const GDM_SERVER = "http://127.0.0.1:3845";

function setupContextMenus() {
  chrome.contextMenus.removeAll(() => {
    chrome.contextMenus.create({
      id: "gdm-download-link",
      title: "Download with Genyx (GDM)",
      contexts: ["link"]
    });
    chrome.contextMenus.create({
      id: "gdm-download-media",
      title: "Download Media with Genyx",
      contexts: ["image", "video", "audio"]
    });
    chrome.contextMenus.create({
      id: "gdm-download-page",
      title: "Download Current Page / Video with Genyx",
      contexts: ["page"]
    });
  });
}

chrome.runtime.onInstalled.addListener(setupContextMenus);
chrome.runtime.onStartup.addListener(setupContextMenus);

chrome.contextMenus.onClicked.addListener((info, tab) => {
  let targetUrl = info.linkUrl || info.srcUrl || info.pageUrl || tab?.url;
  if (!targetUrl) return;

  sendToGDM(targetUrl, tab?.url);
});

chrome.runtime.onMessage.addListener((request, sender, sendResponse) => {
  if (request.action === "download" && request.url) {
    sendToGDM(request.url, request.pageUrl || sender?.tab?.url);
    sendResponse({ status: "ok" });
  }
});

async function sendToGDM(url, pageUrl) {
  let cookieHeader = "";
  try {
    if (pageUrl && chrome.cookies) {
      const cookies = await chrome.cookies.getAll({ url: pageUrl });
      if (cookies && cookies.length > 0) {
        cookieHeader = cookies.map((c) => `${c.name}=${c.value}`).join("; ");
      }
    }
  } catch (err) {
    // Cookie query optional fallback
  }

  try {
    const res = await fetch(`${GDM_SERVER}/api/add`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        url: url,
        cookies: cookieHeader || undefined,
        userAgent: navigator.userAgent
      })
    });

    if (res.ok) {
      showNotification("Download Added", "Sent to Genyx Download Manager");
    } else {
      showNotification("Error Sending URL", "GDM server responded with an error.");
    }
  } catch (err) {
    showNotification("GDM Offline", "Could not connect to Genyx Download Manager. Please ensure GDM is open.");
  }
}

function showNotification(title, message) {
  if (chrome.notifications) {
    chrome.notifications.create({
      type: "basic",
      iconUrl: "icons/icon-48.png",
      title: title,
      message: message
    });
  }
}
