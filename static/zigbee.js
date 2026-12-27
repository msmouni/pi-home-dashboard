function formatValue(value, digits = 0) {
    return value === undefined ? "–" : value.toFixed(digits);
}

// Device names are chosen by the user, they may contain anything
function escapeHtml(text) {
    const element = document.createElement("div");
    element.innerText = text;
    return element.innerHTML;
}

// Text and color of the button of a device
function buttonStyle(device) {
    if (!device.online) {
        return ["OFFLINE", "bg-gray-500"];
    }
    if (device.on === null) {
        return ["UNKNOWN", "bg-gray-500"];
    }
    return device.on
        ? ["TURN OFF", "bg-red-600 hover:bg-red-700"]
        : ["TURN ON", "bg-green-600 hover:bg-green-700"];
}

function deviceButton(device) {
    const [text, color] = buttonStyle(device);
    const usable = device.online && device.on !== null;

    return `
                    <button
                      onclick="switchDevice('${encodeURIComponent(device.id)}', ${!device.on})"
                      ${usable ? "" : "disabled"}
                      class="${color} text-white px-3 py-1 rounded"
                    >
                      ${text}
                    </button>`;
}

const DEVICE_VALUES = [
    { name: "power", label: "⚡ Power", unit: "W", digits: 1 },
    { name: "voltage", label: "🔌 Voltage", unit: "V", digits: 0 },
    { name: "current", label: "🔋 Current", unit: "A", digits: 2 },
];

async function fetchZigbeeDevices() {
    const res = await fetch("/zigbee/devices");
    const devices = await res.json();

    document.getElementById("zigbee-devices").innerHTML = devices
        .map((device) => `
                <div class="bg-gray-700 rounded-lg p-4 shadow">
                  <div class="flex justify-between items-center mb-2">
                    <h5 class="text-lg font-bold">${escapeHtml(device.name)}</h5>
                    ${device.controllable ? deviceButton(device) : ""}
                  </div>

                  <div class="space-y-1 text-sm text-gray-300">
                    ${DEVICE_VALUES.filter(({ name }) => device.controllable || name in device.values)
                .map(({ name, label, unit, digits }) =>
                    `<p>${label}: ${formatValue(device.values[name], digits)} ${unit}</p>`)
                .join("")}
                  </div>
                </div>
              `)
        .join("");
}

// Send a command and show its result
async function sendCommand(url, failure) {
    const status = document.getElementById("zigbee-status");

    try {
        const response = await fetch(url, { method: "POST" });
        status.innerText = await response.text();
    } catch (err) {
        status.innerText = failure;
    }

    // Clear message after 5 seconds
    setTimeout(() => {
        status.innerText = "";
    }, 5000);
}

async function switchDevice(id, on) {
    await sendCommand(`/zigbee/${id}/${on ? "on" : "off"}`, "Failed to control the device");

    // The new state is only shown once confirmed by the device
    setTimeout(fetchZigbeeDevices, 500);
}

async function refreshDevices() {
    document.getElementById("zigbee-status").innerText = "Refreshing devices...";

    await sendCommand("/zigbee/refresh", "Failed to refresh devices");
    fetchZigbeeDevices();
}

let permitJoinEnd = 0; // ms, 0 when joining is disabled
let permitJoinPending = false; // waiting for Zigbee2MQTT to apply a request

function renderPermitJoin() {
    const button = document.getElementById("permit-join");
    const remaining = Math.ceil((permitJoinEnd - Date.now()) / 1000);
    const active = remaining > 0;

    button.disabled = permitJoinPending;
    button.classList.toggle("bg-green-600", !active);
    button.classList.toggle("hover:bg-green-700", !active);
    button.classList.toggle("bg-red-600", active);
    button.classList.toggle("hover:bg-red-700", active);

    if (permitJoinPending) {
        button.innerText = "Please wait...";
    } else {
        button.innerText = active ? `Cancel Join (${remaining}s)` : "Permit Join";
    }
}

setInterval(renderPermitJoin, 1000); // countdown

async function fetchPermitJoin() {
    const res = await fetch("/zigbee/permit_join");
    const status = await res.json();

    permitJoinEnd = status.active ? Date.now() + status.remaining_secs * 1000 : 0;
    renderPermitJoin();

    return status.active;
}

async function togglePermitJoin() {
    const status = document.getElementById("zigbee-status");
    const enable = permitJoinEnd <= Date.now();

    permitJoinPending = true;
    renderPermitJoin();

    try {
        const response = await fetch(
            enable ? "/zigbee/permit_join" : "/zigbee/permit_join/cancel",
            { method: "POST" },
        );

        status.innerText = await response.text();

        // Wait until Zigbee2MQTT reports the change
        let applied = false;
        for (let i = 0; i < 10 && !applied; i++) {
            await new Promise((resolve) => setTimeout(resolve, 500));
            applied = (await fetchPermitJoin()) === enable;
        }

        if (!applied) {
            status.innerText = "No confirmation from Zigbee2MQTT";
        }
    } catch (err) {
        status.innerText = "Failed to update permit join";
    }

    permitJoinPending = false;
    renderPermitJoin();

    // Clear message after 5 seconds
    setTimeout(() => {
        status.innerText = "";
    }, 5000);
}
