function formatValue(value, digits = 0) {
    return value === null ? "–" : value.toFixed(digits);
}

async function fetchZigbeeDevices() {
    const res = await fetch("/zigbee/devices");
    const devices = await res.json();

    const container = document.getElementById("zigbee-devices");

    container.innerHTML = "";

    devices.forEach((device) => {
        container.innerHTML += `
                <div class="bg-gray-700 rounded-lg p-4 shadow">
                  <div class="flex justify-between items-center mb-2">
                    <h5 class="text-lg font-bold">${device.name}</h5>

                    <button
                      onclick="toggleDevice('${device.id}')"
                      ${device.state === null ? "disabled" : ""}
                      class="${device.state === null
                ? "bg-gray-500"
                : device.state
                    ? "bg-red-600 hover:bg-red-700"
                    : "bg-green-600 hover:bg-green-700"
            } text-white px-3 py-1 rounded"
                    >
                      ${device.state === null ? "UNKNOWN" : device.state ? "TURN OFF" : "TURN ON"}
                    </button>
                  </div>

                  <div class="space-y-1 text-sm text-gray-300">
                    <p>⚡ Power: ${formatValue(device.power, 1)} W</p>
                    <p>🔌 Voltage: ${formatValue(device.voltage)} V</p>
                    <p>🔋 Current: ${formatValue(device.current, 2)} A</p>
                  </div>
                </div>
              `;
    });
}

async function toggleDevice(id) {
    await fetch(`/zigbee/${id}/toggle`, {
        method: "POST",
    });

    fetchZigbeeDevices();
}

async function refreshDevices() {
    const status = document.getElementById("zigbee-status");

    status.innerText = "Refreshing devices...";

    try {
        const response = await fetch("/zigbee/refresh", {
            method: "POST",
        });

        const text = await response.text();

        status.innerText = text;

        fetchZigbeeDevices();
    } catch (err) {
        status.innerText = "Failed to refresh devices";
    }

    // Clear message after 5 seconds
    setTimeout(() => {
        status.innerText = "";
    }, 5000);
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
