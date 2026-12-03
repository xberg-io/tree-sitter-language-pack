%define debug_package %{nil}

Name:           example
Version:        1.0
Release:        1%{?dist}
Summary:        Example package
License:        MIT
BuildRequires:  gcc
Requires:       glibc

%description
An example package used by the tags fixture.

%package devel
Summary:        Development files for example
Requires:       example

%description devel
Development files.

%prep
%setup -q

%build
%make_build

%install
%make_install

%files
%{_bindir}/example

%files devel
%{_includedir}/example

%changelog
* Mon Jan 01 2024 Example <example@example.com> - 1.0-1
- Initial package
