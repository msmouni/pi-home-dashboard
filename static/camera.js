const CAMERA_STATUS_INTERVAL = 1000; // ms

const CAMERA_STATUS_TEXT = {
    unauthorized: "Session expired, please log in again",
    not_configured: "Camera not configured",
    connecting: "Connecting to the camera...",
    unreachable: "Dashboard unreachable",
};

let cameraTimer = null; // null when the camera tab is closed
let cameraStreaming = false;
let cameraMode = "playing"; // chosen by the user: "playing", "paused" or "stopped"
let cameraStatus = "connecting"; // last status received
let cameraMoving = false;
let cameraQualityChanges = 0; // to ignore the statuses requested before a change

function openCamera() {
    if (cameraTimer !== null) {
        return;
    }

    cameraTimer = setInterval(fetchCameraStatus, CAMERA_STATUS_INTERVAL);
    renderCamera("connecting");
    fetchCameraStatus();
}

function closeCamera() {
    clearInterval(cameraTimer);
    cameraTimer = null;
    stopCameraStream();
}

function startCameraStream() {
    cameraStreaming = true;
    // Unique URL, for the browser to open a new connection
    document.getElementById("camera-stream").src = `/camera/stream?t=${Date.now()}`;
}

// The server stops reading from the camera when nobody is watching
function stopCameraStream() {
    cameraStreaming = false;
    document.getElementById("camera-stream").removeAttribute("src");
}

async function fetchCameraStatus() {
    const qualityChanges = cameraQualityChanges;
    let status;
    let quality = null;

    try {
        const res = await fetch("/camera/status");
        ({ status, quality } = await res.json());
    } catch (err) {
        status = "unreachable";
    }

    // The tab may have been closed in the meantime
    if (cameraTimer === null) {
        return;
    }

    if (qualityChanges !== cameraQualityChanges) {
        return;
    }

    const available = status === "live" || status === "connecting";

    if (available && cameraMode === "playing" && !cameraStreaming) {
        startCameraStream();
    } else if (!available && cameraStreaming) {
        stopCameraStream();
    }

    const select = document.getElementById("camera-quality");
    select.disabled = quality === null;
    if (quality !== null) {
        select.value = quality;
    }

    renderCamera(status);
}

function renderCamera(status) {
    cameraStatus = status;

    const available = status === "live" || status === "connecting";
    const live = status === "live" && cameraMode === "playing";
    const paused = available && cameraMode === "paused";
    const stopped = available && cameraMode === "stopped";

    document.getElementById("camera-live").classList.toggle("hidden", !live);
    document.getElementById("camera-stream").classList.toggle("invisible", !live);
    document.getElementById("camera-paused").classList.toggle("hidden", !paused);

    const message = document.getElementById("camera-message");
    message.classList.toggle("hidden", live || paused);
    message.innerText = stopped ? "Camera stopped" : (CAMERA_STATUS_TEXT[status] ?? "");

    const pause = document.getElementById("camera-pause");
    pause.disabled = !live && !paused;
    pause.innerText = cameraMode === "paused" ? "Resume" : "Pause";

    // Don't move the camera without seeing where it goes
    document.querySelectorAll("#camera-controls button").forEach((button) => {
        button.disabled = !live || cameraMoving;
    });

    const stop = document.getElementById("camera-stop");
    const start = cameraMode === "stopped";
    stop.innerText = start ? "Start" : "Stop";
    stop.classList.toggle("bg-red-600", !start);
    stop.classList.toggle("hover:bg-red-700", !start);
    stop.classList.toggle("bg-green-600", start);
    stop.classList.toggle("hover:bg-green-700", start);
}

function setCameraMode(mode) {
    cameraMode = mode;

    if (mode === "playing") {
        renderCamera("connecting");
        fetchCameraStatus(); // starts the stream
    } else {
        stopCameraStream();
        renderCamera(cameraStatus);
    }
}

// The stream is closed while paused, only its last image is kept
function toggleCameraPause() {
    if (cameraMode === "paused") {
        setCameraMode("playing");
        return;
    }

    const image = document.getElementById("camera-stream");
    const canvas = document.getElementById("camera-paused");

    canvas.width = image.naturalWidth;
    canvas.height = image.naturalHeight;
    canvas.getContext("2d").drawImage(image, 0, 0);

    setCameraMode("paused");
}

function toggleCameraStop() {
    setCameraMode(cameraMode === "stopped" ? "playing" : "stopped");
}

async function changeCameraQuality(quality) {
    const status = document.getElementById("camera-status");

    cameraQualityChanges++;
    if (cameraMode === "playing") {
        renderCamera("connecting");
    }

    try {
        const response = await fetch(`/camera/quality/${quality}`, { method: "POST" });
        status.innerText = await response.text();
    } catch (err) {
        status.innerText = "Failed to change the camera stream";
    }

    cameraQualityChanges++;
    fetchCameraStatus();
}

async function moveCamera(direction) {
    const status = document.getElementById("camera-status");

    cameraMoving = true;
    renderCamera(cameraStatus);
    status.innerText = `Moving ${direction}...`;

    try {
        const response = await fetch(`/camera/move/${direction}`, { method: "POST" });
        status.innerText = await response.text();
    } catch (err) {
        status.innerText = "Failed to move the camera";
    }

    cameraMoving = false;
    renderCamera(cameraStatus);
}
