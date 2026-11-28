const GDM_SERVER = "http://127.0.0.1:3845";

const statusEl = document.getElementById("status");
const statusTextEl = document.getElementById("status-text");
const urlInput = document.getElementById("url-input");
const sendBtn = document.getElementById("send-btn");
const currTabBtn = document.getElementById("curr-tab-btn");
const msgEl = document.getElementById("msg");

let currentTabUrl = "";

async function checkGdmStatus() {
  try {
    const res = await fetch(`${GDM_SERVER}/api/ping`);
    if (res.ok) {
      statusEl.className = "status-badge connected";
      statusTextEl.textContent = "Online";
      return true;
    }
  } catch (e) {
    // Offline
  }
  statusEl.className = "status-badge";
  statusTextEl.textContent = "Offline";
  return false;
}

function showMessage(text, isError = false) {
  msgEl.textContent = text;
  msgEl.className = `msg ${isError ? 'error' : 'success'}`;
  setTimeout(() => {
    msgEl.textContent = "";
  }, 4000);
}

// Pre-fill active tab URL
chrome.tabs.query({ active: true, currentWindow: true }, (tabs) => {
  if (tabs && tabs[0] && tabs[0].url) {
    currentTabUrl = tabs[0].url;
    if (tabs[0].url.startsWith("http")) {
      urlInput.value = tabs[0].url;
    }
  }
});

currTabBtn.addEventListener("click", () => {
  chrome.tabs.query({ active: true, currentWindow: true }, (tabs) => {
    if (tabs && tabs[0] && tabs[0].url) {
      currentTabUrl = tabs[0].url;
      urlInput.value = tabs[0].url;
      showMessage("Active URL captured");
    }
  });
});

sendBtn.addEventListener("click", async () => {
  const url = urlInput.value.trim();
  if (!url) {
    showMessage("Please enter or capture a URL", true);
    return;
  }

  sendBtn.disabled = true;
  sendBtn.textContent = "Sending...";

  let cookieHeader = "";
  try {
    if (currentTabUrl && chrome.cookies) {
      const cookies = await chrome.cookies.getAll({ url: currentTabUrl });
      if (cookies && cookies.length > 0) {
        cookieHeader = cookies.map((c) => `${c.name}=${c.value}`).join("; ");
      }
    }
  } catch (e) {}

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
      showMessage("Sent to Genyx Download Manager!");
      setTimeout(() => window.close(), 1200);
    } else {
      showMessage("Server returned an error", true);
    }
  } catch (err) {
    showMessage("GDM is not running. Launch GDM to continue.", true);
  } finally {
    sendBtn.disabled = false;
    sendBtn.innerHTML = "<span>⬇ Send to Genyx Downloader</span>";
  }
});

checkGdmStatus();
