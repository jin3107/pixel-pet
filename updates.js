// Updates from GitHub Releases (electron-updater). Nothing is downloaded until the user says yes.
const { app, dialog } = require('electron');
const { autoUpdater } = require('electron-updater');

const FIRST_CHECK_MS = 60 * 1000;
const CHECK_EVERY_MS = 6 * 60 * 60 * 1000;

let available = null; // version number waiting to be installed
let downloading = false;
let onChange = () => {};
let announce = () => {};

autoUpdater.autoDownload = false;
autoUpdater.on('update-downloaded', () => autoUpdater.quitAndInstall());
autoUpdater.on('error', (err) => console.log(`[update] ${err.message}`));

function info(message, detail) {
  return dialog.showMessageBox({ type: 'info', title: 'Pixel Pet', message, detail });
}

async function look() {
  const result = await autoUpdater.checkForUpdates();
  const found = result?.isUpdateAvailable ? result.updateInfo.version : null;
  const isNews = found && found !== available;
  available = found;
  onChange();
  return isNews;
}

async function install() {
  const { response } = await dialog.showMessageBox({
    type: 'question',
    title: 'Pixel Pet',
    message: `Có bản ${available}. Tải về và cài đặt?`,
    detail: 'Pet sẽ tự đóng để cài rồi mở lại.',
    buttons: ['Cập nhật', 'Để sau'],
    defaultId: 0,
    cancelId: 1,
  });
  if (response !== 0) return;
  downloading = true;
  onChange();
  try {
    await autoUpdater.downloadUpdate();
  } catch (err) {
    info('Không tải được bản cập nhật', err.message);
  }
  downloading = false;
  onChange();
}

// The tray item: looks for a new version, or installs the one already found.
async function fromMenu() {
  if (!available) {
    try {
      await look();
    } catch (err) {
      info('Không kiểm tra được cập nhật', err.message);
      return;
    }
    if (!available) {
      info(`Bạn đang dùng bản mới nhất (${app.getVersion()}).`);
      return;
    }
  }
  await install();
}

function menuItem() {
  if (downloading) return { label: 'Đang tải bản cập nhật...', enabled: false };
  // A dev run has no installed app to replace.
  return {
    label: available ? `Cập nhật lên ${available}...` : 'Kiểm tra cập nhật',
    enabled: app.isPackaged,
    click: fromMenu,
  };
}

// changed: redraw the tray menu. say: tell the user once about a newly found version.
function start({ changed, say }) {
  onChange = changed;
  announce = say;
  if (!app.isPackaged) return;
  const quietCheck = () =>
    look()
      .then((isNews) => isNews && announce(`Có bản ${available} rồi đó! Mở menu ở khay hệ thống để cập nhật nha.`))
      .catch(() => {});
  setTimeout(quietCheck, FIRST_CHECK_MS);
  setInterval(quietCheck, CHECK_EVERY_MS);
}

module.exports = { start, menuItem };
