const { invoke } = window.__TAURI__.tauri;

let currentSettings = {};
let protectedProcesses = [];

document.addEventListener('DOMContentLoaded', async () => {
    await loadSettings();
    setupEventListeners();
});

async function loadSettings() {
    try {
        // Load current settings from backend
        currentSettings = await invoke('get_settings');
        
        // Apply settings to UI
        document.getElementById('startAtLogin').checked = currentSettings.start_at_login;
        document.getElementById('showNotifications').checked = currentSettings.show_notifications;
        document.getElementById('autoHideWindow').checked = currentSettings.auto_hide_window;
        document.getElementById('refreshInterval').value = currentSettings.refresh_interval;
        document.getElementById('showPortCount').checked = currentSettings.show_port_count_in_tray;
        
        // Load protected processes
        protectedProcesses = await invoke('get_protected_processes');
        renderProtectedProcesses();
    } catch (error) {
        console.error('Failed to load settings:', error);
        showNotification('Failed to load settings', 'error');
    }
}

function renderProtectedProcesses() {
    const listEl = document.getElementById('protectedList');
    
    if (protectedProcesses.length === 0) {
        listEl.innerHTML = '<p style="text-align: center; color: var(--text-secondary);">No protected processes</p>';
        return;
    }
    
    listEl.innerHTML = protectedProcesses.map(process => `
        <div class="protected-item">
            <span>${escapeHtml(process)}</span>
            <button class="remove-protected" onclick="removeProtectedProcess('${escapeHtml(process)}')">Remove</button>
        </div>
    `).join('');
}

async function addProtectedProcess() {
    const input = document.getElementById('newProtectedProcess');
    const processName = input.value.trim();
    
    if (!processName) {
        showNotification('Please enter a process name', 'error');
        return;
    }
    
    if (protectedProcesses.includes(processName)) {
        showNotification('Process already protected', 'error');
        return;
    }
    
    try {
        await invoke('add_protected_process', { processName });
        protectedProcesses.push(processName);
        renderProtectedProcesses();
        input.value = '';
        showNotification(`Added ${processName} to protected processes`, 'success');
    } catch (error) {
        console.error('Failed to add protected process:', error);
        showNotification('Failed to add protected process', 'error');
    }
}

async function removeProtectedProcess(processName) {
    try {
        await invoke('remove_protected_process', { processName });
        protectedProcesses = protectedProcesses.filter(p => p !== processName);
        renderProtectedProcesses();
        showNotification(`Removed ${processName} from protected processes`, 'success');
    } catch (error) {
        console.error('Failed to remove protected process:', error);
        showNotification('Failed to remove protected process', 'error');
    }
}

async function saveSettings() {
    const settings = {
        start_at_login: document.getElementById('startAtLogin').checked,
        show_notifications: document.getElementById('showNotifications').checked,
        auto_hide_window: document.getElementById('autoHideWindow').checked,
        refresh_interval: parseInt(document.getElementById('refreshInterval').value),
        show_port_count_in_tray: document.getElementById('showPortCount').checked
    };
    
    try {
        await invoke('save_settings', { settings });
        showNotification('Settings saved successfully', 'success');
        
        // Close window after a short delay
        setTimeout(() => {
            window.close();
        }, 1000);
    } catch (error) {
        console.error('Failed to save settings:', error);
        showNotification('Failed to save settings', 'error');
    }
}

async function resetSettings() {
    if (!confirm('Are you sure you want to reset all settings to defaults?')) {
        return;
    }
    
    try {
        await invoke('reset_settings');
        await loadSettings();
        showNotification('Settings reset to defaults', 'success');
    } catch (error) {
        console.error('Failed to reset settings:', error);
        showNotification('Failed to reset settings', 'error');
    }
}

function setupEventListeners() {
    // Enter key in input field
    document.getElementById('newProtectedProcess').addEventListener('keypress', (e) => {
        if (e.key === 'Enter') {
            addProtectedProcess();
        }
    });
    
    // Validate refresh interval
    document.getElementById('refreshInterval').addEventListener('change', (e) => {
        const value = parseInt(e.target.value);
        if (value < 1) e.target.value = 1;
        if (value > 60) e.target.value = 60;
    });
}

function showNotification(message, type = 'info') {
    const toastContainer = document.getElementById('toastContainer');
    const toast = document.createElement('div');
    toast.className = `toast ${type}`;
    
    const icon = {
        success: '✓',
        error: '✕',
        info: 'ℹ'
    }[type] || 'ℹ';
    
    toast.innerHTML = `
        <span class="toast-icon">${icon}</span>
        <span class="toast-message">${message}</span>
        <button class="toast-close">✕</button>
    `;
    
    toastContainer.appendChild(toast);
    
    const timeout = setTimeout(() => {
        removeToast(toast);
    }, 5000);
    
    toast.querySelector('.toast-close').addEventListener('click', () => {
        clearTimeout(timeout);
        removeToast(toast);
    });
}

function removeToast(toast) {
    toast.style.animation = 'fadeOut 0.3s ease-out forwards';
    setTimeout(() => {
        toast.remove();
    }, 300);
}

function escapeHtml(text) {
    const div = document.createElement('div');
    div.textContent = text;
    return div.innerHTML;
}

// Make functions available globally for onclick handlers
window.addProtectedProcess = addProtectedProcess;
window.removeProtectedProcess = removeProtectedProcess;
window.saveSettings = saveSettings;
window.resetSettings = resetSettings;