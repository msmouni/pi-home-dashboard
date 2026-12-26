const TABS = {
    sensors: { open: () => fetchAll(), close: () => { } },
    camera: { open: () => openCamera(), close: () => closeCamera() },
};

let activeTab = null;

// The tab is kept in the URL (#sensors, #camera), so that it is still selected after reloading the page
function showTabFromUrl() {
    const name = window.location.hash.slice(1);

    showTab(Object.hasOwn(TABS, name) ? name : "sensors");
}

function showTab(name) {
    if (name === activeTab) {
        return;
    }

    if (activeTab !== null) {
        TABS[activeTab].close();
    }
    activeTab = name;

    Object.keys(TABS).forEach((tab) => {
        const active = tab === name;
        const link = document.getElementById(`tab-${tab}`);

        document.getElementById(`panel-${tab}`).classList.toggle("hidden", !active);

        link.classList.toggle("border-cyan-400", active);
        link.classList.toggle("text-cyan-300", active);
        link.classList.toggle("border-transparent", !active);
        link.classList.toggle("text-gray-400", !active);
        link.classList.toggle("hover:text-gray-200", !active);

        if (active) {
            link.setAttribute("aria-current", "page");
        } else {
            link.removeAttribute("aria-current");
        }
    });

    // After showing the panel: charts can't be sized while hidden
    TABS[name].open();
}

window.addEventListener("hashchange", showTabFromUrl);
window.addEventListener("DOMContentLoaded", showTabFromUrl);
