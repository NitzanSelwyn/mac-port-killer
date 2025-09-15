const { invoke } = window.__TAURI__.tauri;
const { message } = window.__TAURI__.dialog;

let allPorts = [];
let filteredPorts = [];
let sortColumn = 'port';
let sortDirection = 'asc';
let refreshInterval = null;

document.addEventListener('DOMContentLoaded', () => {
    initializeEventListeners();
    refreshPorts();
    startAutoRefresh();
});

function initializeEventListeners() {
    // Search functionality
    const searchInput = document.getElementById('searchInput');
    const clearSearch = document.getElementById('clearSearch');
    
    searchInput.addEventListener('input', (e) => {
        clearSearch.style.display = e.target.value ? 'block' : 'none';
        filterPorts();
    });
    
    clearSearch.addEventListener('click', () => {
        searchInput.value = '';
        clearSearch.style.display = 'none';
        filterPorts();
    });

    // Filter controls
    document.getElementById('protocolFilter').addEventListener('change', filterPorts);
    document.getElementById('stateFilter').addEventListener('change', filterPorts);
    
    // Refresh button
    document.getElementById('refreshButton').addEventListener('click', refreshPorts);
    
    // Sort functionality
    document.querySelectorAll('th[data-sort]').forEach(th => {
        th.addEventListener('click', () => sortTable(th.dataset.sort));
    });
    
    // Dialog buttons
    document.getElementById('cancelButton').addEventListener('click', closeDialog);
    
    // Keyboard shortcuts
    document.addEventListener('keydown', (e) => {
        if (e.metaKey && e.key === 'r') {
            e.preventDefault();
            refreshPorts();
        }
        if (e.metaKey && e.key === 'f') {
            e.preventDefault();
            searchInput.focus();
        }
        if (e.key === 'Escape') {
            closeDialog();
        }
    });
}

async function refreshPorts() {
    const refreshButton = document.getElementById('refreshButton');
    refreshButton.classList.add('refreshing');
    refreshButton.disabled = true;
    
    // Show loading skeleton for first load
    if (allPorts.length === 0) {
        showLoadingSkeleton();
    }
    
    try {
        console.log('Calling get_ports...');
        const newPorts = await invoke('get_ports');
        console.log('Received ports:', newPorts.length, newPorts);
        
        // Detect new and removed ports for animations
        const oldPortNumbers = new Set(allPorts.map(p => p.port));
        const newPortNumbers = new Set(newPorts.map(p => p.port));
        
        const addedPorts = newPorts.filter(p => !oldPortNumbers.has(p.port));
        const removedPorts = allPorts.filter(p => !newPortNumbers.has(p.port));
        
        allPorts = newPorts;
        console.log('Set allPorts to:', allPorts.length);
        filterPorts();
        updateStats();
        
        // Show notification only for significant changes
        if (addedPorts.length > 0) {
            showNotification(`${addedPorts.length} new port(s) detected`, 'info');
        }
        if (removedPorts.length > 0 && allPorts.length > 0) {
            showNotification(`${removedPorts.length} port(s) closed`, 'info');
        }
    } catch (error) {
        console.error('Failed to get ports:', error);
        showNotification('Failed to refresh ports: ' + error, 'error');
    } finally {
        refreshButton.classList.remove('refreshing');
        refreshButton.disabled = false;
    }
}

function filterPorts() {
    const searchTerm = document.getElementById('searchInput').value.toLowerCase();
    const protocolFilter = document.getElementById('protocolFilter').value;
    const stateFilter = document.getElementById('stateFilter').value;
    
    console.log('Filtering', allPorts.length, 'ports');
    filteredPorts = allPorts.filter(port => {
        const matchesSearch = !searchTerm || 
            port.port.toString().includes(searchTerm) ||
            port.process_name.toLowerCase().includes(searchTerm) ||
            port.pid.toString().includes(searchTerm) ||
            port.protocol.toLowerCase().includes(searchTerm) ||
            port.state.toLowerCase().includes(searchTerm);
            
        const matchesProtocol = !protocolFilter || port.protocol === protocolFilter;
        const matchesState = !stateFilter || port.state === stateFilter;
        
        return matchesSearch && matchesProtocol && matchesState;
    });
    
    console.log('Filtered to', filteredPorts.length, 'ports');
    sortPorts();
    renderTable();
}

function sortTable(column) {
    if (sortColumn === column) {
        sortDirection = sortDirection === 'asc' ? 'desc' : 'asc';
    } else {
        sortColumn = column;
        sortDirection = 'asc';
    }
    
    // Update sort indicators
    document.querySelectorAll('th[data-sort]').forEach(th => {
        th.classList.remove('sort-asc', 'sort-desc');
        if (th.dataset.sort === column) {
            th.classList.add(sortDirection === 'asc' ? 'sort-asc' : 'sort-desc');
        }
    });
    
    sortPorts();
    renderTable();
}

function sortPorts() {
    filteredPorts.sort((a, b) => {
        let aVal = a[sortColumn];
        let bVal = b[sortColumn];
        
        // Handle numeric vs string sorting
        if (typeof aVal === 'number' && typeof bVal === 'number') {
            return sortDirection === 'asc' ? aVal - bVal : bVal - aVal;
        } else {
            aVal = String(aVal).toLowerCase();
            bVal = String(bVal).toLowerCase();
            if (sortDirection === 'asc') {
                return aVal < bVal ? -1 : aVal > bVal ? 1 : 0;
            } else {
                return aVal > bVal ? -1 : aVal < bVal ? 1 : 0;
            }
        }
    });
}

function renderTable() {
    console.log('Rendering table with', filteredPorts.length, 'ports');
    const tbody = document.getElementById('portsTableBody');
    const emptyState = document.getElementById('emptyState');
    const tableContainer = document.querySelector('.table-container');
    
    if (filteredPorts.length === 0) {
        tbody.innerHTML = '<tr><td colspan="8" class="loading">No ports found</td></tr>';
        emptyState.style.display = allPorts.length === 0 ? 'block' : 'none';
        tableContainer.style.display = allPorts.length === 0 ? 'none' : 'block';
        return;
    }
    
    emptyState.style.display = 'none';
    tableContainer.style.display = 'block';
    
    tbody.innerHTML = filteredPorts.map(port => `
        <tr>
            <td><strong>${port.port}</strong></td>
            <td class="process-name">${escapeHtml(port.process_name)}</td>
            <td>${port.pid}</td>
            <td>${port.protocol}</td>
            <td>${escapeHtml(port.local_address)}</td>
            <td>${port.remote_address ? escapeHtml(port.remote_address) : '-'}</td>
            <td><span class="state-badge state-${port.state.toLowerCase().replace('_', '-')}">${port.state}</span></td>
            <td>
                ${getActionButton(port)}
            </td>
        </tr>
    `).join('');
    
    // Add click handlers to kill buttons
    document.querySelectorAll('.kill-button').forEach(button => {
        button.addEventListener('click', (e) => {
            const port = parseInt(e.target.dataset.port);
            const processName = e.target.dataset.process;
            const pid = parseInt(e.target.dataset.pid);
            showKillConfirmation(port, processName, pid);
        });
    });
}

function getActionButton(port) {
    const protectedProcesses = ['kernel_task', 'launchd', 'WindowServer', 'loginwindow'];
    const isProtected = protectedProcesses.includes(port.process_name);
    
    if (isProtected) {
        return '<button class="kill-button protected" disabled title="Protected process">Protected</button>';
    }
    
    return `<button class="kill-button" data-port="${port.port}" data-process="${escapeHtml(port.process_name)}" data-pid="${port.pid}">Kill</button>`;
}

function showKillConfirmation(port, processName, pid) {
    const dialog = document.getElementById('confirmDialog');
    const message = document.getElementById('confirmMessage');
    const confirmButton = document.getElementById('confirmButton');
    
    message.innerHTML = `
        Are you sure you want to terminate <strong>${processName}</strong>?<br>
        <br>
        Port: <strong>${port}</strong><br>
        PID: <strong>${pid}</strong><br>
        <br>
        This action cannot be undone.
    `;
    
    confirmButton.onclick = () => killPort(port);
    
    dialog.style.display = 'flex';
}

async function killPort(port) {
    closeDialog();
    
    try {
        const result = await invoke('kill_port', { port: port, force: false });
        
        if (result.success) {
            showNotification(result.message, 'success');
            setTimeout(refreshPorts, 500);
        } else {
            const shouldForce = await message(
                result.message + '\n\nWould you like to force terminate the process?',
                {
                    title: 'Process Termination Failed',
                    type: 'warning',
                    buttons: ['Cancel', 'Force Terminate']
                }
            );
            
            if (shouldForce === 'Force Terminate') {
                const forceResult = await invoke('kill_port', { port: port, force: true });
                showNotification(forceResult.message, forceResult.success ? 'success' : 'error');
                if (forceResult.success) {
                    setTimeout(refreshPorts, 500);
                }
            }
        }
    } catch (error) {
        console.error('Failed to kill port:', error);
        showNotification('Failed to kill process: ' + error, 'error');
    }
}

function closeDialog() {
    document.getElementById('confirmDialog').style.display = 'none';
}

function updateStats() {
    document.getElementById('portCount').textContent = `${filteredPorts.length} ports`;
    document.getElementById('lastUpdate').textContent = `Last updated: ${new Date().toLocaleTimeString()}`;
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
    
    // Auto remove after 5 seconds
    const timeout = setTimeout(() => {
        removeToast(toast);
    }, 5000);
    
    // Close button handler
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

function showLoadingSkeleton() {
    const tbody = document.getElementById('portsTableBody');
    const skeletonRows = Array(5).fill(0).map(() => `
        <tr class="skeleton-row">
            <td><div class="skeleton"></div></td>
            <td><div class="skeleton"></div></td>
            <td><div class="skeleton"></div></td>
            <td><div class="skeleton"></div></td>
            <td><div class="skeleton"></div></td>
            <td><div class="skeleton"></div></td>
            <td><div class="skeleton"></div></td>
            <td><div class="skeleton"></div></td>
        </tr>
    `).join('');
    
    tbody.innerHTML = skeletonRows;
}

function escapeHtml(text) {
    const div = document.createElement('div');
    div.textContent = text;
    return div.innerHTML;
}

function startAutoRefresh() {
    // Refresh every 5 seconds
    refreshInterval = setInterval(refreshPorts, 5000);
}

function stopAutoRefresh() {
    if (refreshInterval) {
        clearInterval(refreshInterval);
        refreshInterval = null;
    }
}

// Clean up on page unload
window.addEventListener('beforeunload', () => {
    stopAutoRefresh();
});