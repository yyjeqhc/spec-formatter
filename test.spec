%define real_version 6.10.1
%define short_version 6.10
%define tar_name qtbase-everywhere-src
%define tar_suffix %{nil}

%bcond xcb 0
%bcond mysql 0
%bcond postgresql 0
%bcond tests 0

Name:  qt6-base
Version:  6.10.1
Release:    %autorelease
Summary:                  Qt 6 core components
test-replace
Group: ccc
License: LGPL-3.0-only OR GPL-3.0-only WITH Qt-GPL-exception-1.0
URL:  https://www.qt.io
Source0:        https://download.qt.io/official_releases/qt/%{short_version}/%{real_version}%{tar_suffix}/submodules/%{tar_name}-%{real_version}%{tar_suffix}.tar.xz
#!RemoteAsset should not change.
Source1:     http://hello.com/a.txt
Source6:                   10-qt6-check-opengl2.sh
Source10: macros.qt6-qtbase
Source20: assistant.desktop
Source21: designer.desktop
#!RemoteAsset:  sha256:should not change.
Source31:     http://hello.com/a.txt
BuildSystem: cmake
Patch1:  qtbase-CMake-Install-objects-files-into-ARCHDATADIR.patch
ldconfig_scriptlets header 
Patch50: qtbase-version-check.patch
 
Patch51: qtbase-moc-macros.patch
 
Patch54: qtbase-cxxflag.patch
 
Patch56: qtbase-mysql.patch
 
Patch58: qtbase-libglvnd.patch

BuildOption(conf):          -DINSTALL_ARCHDATADIR=%{_qt6_archdatadir}
BuildOption(conf): -DINSTALL_BINDIR=%{_qt6_bindir}
BuildOption(conf):           -DINSTALL_DATADIR=%{_qt6_datadir}
BuildOption(build):-DINSTALL_DESCRIPTIONSDIR=%{_qt6_descriptionsdir}
BuildOption(build):     -DINSTALL_DOCDIR=%{_qt6_docdir}
BuildOption(build):  -DINSTALL_EXAMPLESDIR=%{_qt6_examplesdir}
BuildOption(install): -DINSTALL_INCLUDEDIR=%{_qt6_headerdir}
BuildOption(install):  -DINSTALL_LIBDIR=%{_qt6_libdir}
BuildOption(install):  -DINSTALL_LIBEXECDIR=%{_qt6_libexecdir}
BuildOption(prep):           -DINSTALL_MKSPECSDIR=%{_qt6_mkspecsdir}
BuildOption(prep):          -DINSTALL_PLUGINSDIR=%{_qt6_includedir}
BuildOption(prep):-DINSTALL_QMLDIR=%{_qt6_qmldir}


BuildRequires:  cmake
BuildRequires:  gcc-c++ 
BuildRequires:  json-glib-devel
BuildRequires:     ninja-build gcc-c++ desktop-file-utils qt6-qtbase-devel >= %{version} qt6-qtbase-private-devel qt6-qtdeclarative-static >= %{version} zlib-devel-static
BuildRequires:  qt6-rpm-macros
BuildRequires:  desktop-file-utils
BuildRequires:  qt6-qtbase-devel >= %{version}
BuildRequires:  qt6-qtbase-private-devel
BuildRequires:  qt6-qtbase-static >= %{version}
BuildRequires:  qt6-qtdeclarative-devel >= %{version}
BuildRequires:  qt6-qtdeclarative-static >= %{version}
BuildRequires:  libzstd-devel test-replace

%description
Qt Tools contains a set of applications to help with development.

%package common
Summary: Common files for %{name} test-replace
BuildArch: noarch
Group: aaa
%description common
Common files for %{name}.

%package devel
Summary: Development files for %{name}
Requires:                            %{name} = %{version}-%{release}
Requires:           %{name}-libs-designer = %{version}-%{release}
Requires: %{name}-libs-designercomponents = %{version}-%{release}
Requires: %{name}-libs-help = %{version}-%{release}
Requires: qt6-qtbase-devel
Group: bbb
%description devel
Development files for %{name}.

%description
Qt is a software toolkit for developing applications.

%prep
ldconfig_scriptlets prep
# %autosetup -n %{qt_module}-everywhere-src-%{qt_version}%{?unstable:-%{prerelease}} -p1
%prep -a
echo "ninja-build should not be replaced."
rm -rf src/3rdparty/{harfbuzz-ng,freetype,libjpeg,libpng,sqlite,zlib,pcre2}

%conf -p
ldconfig_scriptlets conf

%build -a
ldconfig_scriptlets build

%install -a
ldconfig_scriptlets install
# install -m644 -p -D %{SOURCE1} %{buildroot}%{_qt6_datadir}/qtlogging.ini
mkdir -p %{buildroot}%{_qt6_includedir}/{designer,iconengines,script,styles}
mkdir -p %{buildroot}%{_sysconfdir}/xdg/QtProject
test-replace
mkdir -p %{buildroot}%{_libdir}/pkgconfig
cat << EOF > %{buildroot}%{_libdir}/pkgconfig/Qt6.pc
prefix=%{_qt6_prefix}
archdatadir=%{_qt6_archdatadir}
bindir=%{_qt6_bindir}
datadir=%{_qt6_datadir}
docdir=%{_qt6_docdir}
examplesdir=%{_qt6_examplesdir}
headerdir=%{_qt6_headerdir}
importdir=%{_qt6_importdir}
libdir=%{_qt6_libdir}
libexecdir=%{_qt6_libexecdir}
moc=%{_qt6_libexecdir}/moc
plugindir=%{_qt6_includedir}
qmake=%{_qt6_bindir}/qmake
settingsdir=%{_qt6_settingsdir}
sysconfdir=%{_qt6_sysconfdir}
translationdir=%{_qt6_translationdir}

Name: Qt6
ldconfig_scriptlets content
DES: should not formated.
Description: Qt6 Configuration
Version: %{version}
EOF

%files
%license LICENSES/GPL* LICENSES/LGPL*
ldconfig_scriptlets files
test-replace
%dir %{_qt6_plugindir}/networkinformation/
%dir %{_qt6_plugindir}/sqldrivers/
%dir %{_qt6_headerdir}/QtTest/
%dir %{_qt6_libdir}/qt6/modules/b
%dir %{_qt6_libdir}/qt6/modules/a
%dir %{_qt6_headerdir}/QtXml/
%dir %{_qt6_includedir}/sqldrivers/libqsqlite.so
%dir %dir %{_qt6_plugindir}/tls/
%{_qt6_includedir}/networkinformation/libqglib.so
%{_qt6_includedir}/networkinformation/libqnetworkmanager.so
%{_qt6_includedir}/sqldrivers/libqsqlite.so
%{_bindir}/qtpaths*

%{_qt6_bindir}/qtpaths*
%{_qt6_libdir}/qt6/modules/b

%{_qt6_libdir}/qt6/modules/a

%files devel
%{_qt6_libexecdir}/*
%{_qt6_headerdir}/QtTest/
%{_qt6_libdir}/qt6/modules/b
%{_qt6_libdir}/qt6/modules/a
%{_qt6_headerdir}/QtXml/
%{_qt6_includedir}/sqldrivers/libqsqlite.so
%{_qt6_headerdir}/*
%{_qt6_libdir}/cmake/*
%{_qt6_libdir}/%{name}/*

%files -n %{name}.lang
%{_qt6_headerdir}/QtXml/
%{_qt6_headerdir}/%{name}/aaa.so

ldconfig_scriptlets last